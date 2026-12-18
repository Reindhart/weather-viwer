//! Minimal Mapbox Vector Tile (MVT 2.1) decoder for the OpenFreeMap base map (OpenMapTiles schema).
//! Keeps only the layers the map draws and the tags it styles by (class, name, rank, admin_level).

/// Layers the base map draws; everything else in the tile is skipped while decoding.
pub const LAYERS: [&str; 8] = [
    "water",
    "waterway",
    "landcover",
    "park",
    "boundary",
    "transportation",
    "place",
    "landuse",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Point,
    Line,
    Polygon,
}

#[derive(Debug, Clone)]
pub struct Feature {
    pub kind: Kind,
    pub class: String,
    pub name: Option<String>,
    pub rank: i64,
    pub admin_level: i64,
    pub maritime: bool,
    /// Rings (polygons), lines or points, in tile units 0..=1 (may overshoot slightly: tile buffer).
    pub parts: Vec<Vec<(f32, f32)>>,
}

#[derive(Debug, Clone)]
pub struct Layer {
    pub name: String,
    pub features: Vec<Feature>,
}

#[derive(Debug, Clone, Default)]
pub struct Tile {
    pub layers: Vec<Layer>,
}

impl Tile {
    pub fn layer(&self, name: &str) -> impl Iterator<Item = &Feature> {
        self.layers
            .iter()
            .filter(move |l| l.name == name)
            .flat_map(|l| &l.features)
    }
}

// ——— protobuf wire format ———

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }
    fn done(&self) -> bool {
        self.pos >= self.buf.len()
    }
    fn varint(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *self.buf.get(self.pos).ok_or("varint truncado")?;
            self.pos += 1;
            v |= u64::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err("varint demasiado largo".into())
    }
    fn bytes(&mut self) -> Result<&'a [u8], String> {
        let len = self.varint()? as usize;
        let end = self
            .pos
            .checked_add(len)
            .filter(|e| *e <= self.buf.len())
            .ok_or("campo truncado")?;
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }
    /// (field number, wire type)
    fn key(&mut self) -> Result<(u64, u8), String> {
        let k = self.varint()?;
        Ok((k >> 3, (k & 7) as u8))
    }
    fn skip(&mut self, wire: u8) -> Result<(), String> {
        match wire {
            0 => self.varint().map(|_| ()),
            1 => self.advance(8),
            2 => self.bytes().map(|_| ()),
            5 => self.advance(4),
            w => Err(format!("tipo de campo desconocido {w}")),
        }
    }
    fn advance(&mut self, n: usize) -> Result<(), String> {
        if self.pos + n > self.buf.len() {
            return Err("campo truncado".into());
        }
        self.pos += n;
        Ok(())
    }
    fn packed(&mut self) -> Result<Vec<u32>, String> {
        let mut r = Reader::new(self.bytes()?);
        let mut out = vec![];
        while !r.done() {
            out.push(r.varint()? as u32);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
enum Val {
    Str(String),
    Int(i64),
    Other,
}

fn value(buf: &[u8]) -> Result<Val, String> {
    let mut r = Reader::new(buf);
    let mut v = Val::Other;
    while !r.done() {
        match r.key()? {
            (1, 2) => v = Val::Str(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (2, 5) => {
                let b: [u8; 4] = r
                    .buf
                    .get(r.pos..r.pos + 4)
                    .ok_or("float truncado")?
                    .try_into()
                    .unwrap();
                r.pos += 4;
                v = Val::Int(f32::from_le_bytes(b) as i64);
            }
            (3, 1) => {
                let b: [u8; 8] = r
                    .buf
                    .get(r.pos..r.pos + 8)
                    .ok_or("double truncado")?
                    .try_into()
                    .unwrap();
                r.pos += 8;
                v = Val::Int(f64::from_le_bytes(b) as i64);
            }
            (4 | 5, 0) => v = Val::Int(r.varint()? as i64),
            (6, 0) => v = Val::Int(zigzag(r.varint()? as u32) as i64),
            (7, 0) => v = Val::Int(r.varint()? as i64), // bool
            (_, w) => r.skip(w)?,
        }
    }
    Ok(v)
}

fn zigzag(n: u32) -> i32 {
    ((n >> 1) as i32) ^ -((n & 1) as i32)
}

// Command-encoded geometry → parts in tile units.
fn geometry(cmds: &[u32], extent: f32) -> Vec<Vec<(f32, f32)>> {
    let (mut parts, mut cur): (Vec<Vec<(f32, f32)>>, Vec<(f32, f32)>) = (vec![], vec![]);
    let (mut x, mut y, mut i) = (0i32, 0i32, 0usize);
    while i < cmds.len() {
        let (id, count) = (cmds[i] & 7, (cmds[i] >> 3) as usize);
        i += 1;
        match id {
            1 | 2 => {
                for _ in 0..count {
                    let (Some(dx), Some(dy)) = (cmds.get(i), cmds.get(i + 1)) else {
                        break;
                    };
                    i += 2;
                    x += zigzag(*dx);
                    y += zigzag(*dy);
                    if id == 1 && !cur.is_empty() {
                        parts.push(std::mem::take(&mut cur));
                    }
                    cur.push((x as f32 / extent, y as f32 / extent));
                }
            }
            7 => {
                if let Some(first) = cur.first().copied() {
                    cur.push(first);
                }
            }
            _ => break,
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts
}

fn layer(buf: &[u8]) -> Result<Option<Layer>, String> {
    let mut r = Reader::new(buf);
    let (mut name, mut keys, mut values, mut extent, mut raw) =
        (String::new(), vec![], vec![], 4096u32, vec![]);
    while !r.done() {
        match r.key()? {
            (1, 2) => name = String::from_utf8_lossy(r.bytes()?).into_owned(),
            (2, 2) => raw.push(r.bytes()?),
            (3, 2) => keys.push(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (4, 2) => values.push(value(r.bytes()?)?),
            (5, 0) => extent = r.varint()? as u32,
            (_, w) => r.skip(w)?,
        }
        if !name.is_empty() && !LAYERS.contains(&name.as_str()) {
            return Ok(None);
        }
    }
    let mut features = Vec::with_capacity(raw.len());
    for f in raw {
        let mut r = Reader::new(f);
        let (mut tags, mut kind, mut geom) = (vec![], 0u64, vec![]);
        while !r.done() {
            match r.key()? {
                (2, 2) => tags = r.packed()?,
                (3, 0) => kind = r.varint()?,
                (4, 2) => geom = r.packed()?,
                (_, w) => r.skip(w)?,
            }
        }
        let kind = match kind {
            1 => Kind::Point,
            2 => Kind::Line,
            3 => Kind::Polygon,
            _ => continue,
        };
        let mut feat = Feature {
            kind,
            class: String::new(),
            name: None,
            rank: 99,
            admin_level: 99,
            maritime: false,
            parts: geometry(&geom, extent as f32),
        };
        let mut name_es = None;
        for pair in tags.chunks_exact(2) {
            let (Some(k), Some(v)) = (keys.get(pair[0] as usize), values.get(pair[1] as usize))
            else {
                continue;
            };
            match (k.as_str(), v) {
                ("class", Val::Str(s)) => feat.class = s.clone(),
                ("name", Val::Str(s)) => feat.name = Some(s.clone()),
                ("name:es", Val::Str(s)) => name_es = Some(s.clone()),
                ("rank", Val::Int(n)) => feat.rank = *n,
                ("admin_level", Val::Int(n)) => feat.admin_level = *n,
                ("maritime", Val::Int(n)) => feat.maritime = *n == 1,
                _ => {}
            }
        }
        feat.name = name_es.or(feat.name);
        features.push(feat);
    }
    Ok(Some(Layer { name, features }))
}

pub fn decode(buf: &[u8]) -> Result<Tile, String> {
    let mut r = Reader::new(buf);
    let mut tile = Tile::default();
    while !r.done() {
        match r.key()? {
            (3, 2) => {
                if let Some(l) = layer(r.bytes()?)? {
                    tile.layers.push(l);
                }
            }
            (_, w) => r.skip(w)?,
        }
    }
    Ok(tile)
}

#[cfg(test)]
mod tests {
    use super::*;


    fn varint(mut v: u64, out: &mut Vec<u8>) {
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    fn field(n: u64, bytes: &[u8], out: &mut Vec<u8>) {
        varint(n << 3 | 2, out);
        varint(bytes.len() as u64, out);
        out.extend_from_slice(bytes);
    }
    fn packed(vals: &[u32]) -> Vec<u8> {
        let mut b = vec![];
        vals.iter().for_each(|v| varint(*v as u64, &mut b));
        b
    }
    fn zz(n: i32) -> u32 {
        ((n << 1) ^ (n >> 31)) as u32
    }

    #[test]
    fn decodes_a_polygon_with_tags_and_skips_unused_layers() {
        // Square 0,0 → 2048,0 → 2048,2048 → 0,2048 closed, class "lake", name "Chapala", name:es wins.
        let geom = packed(&[
            9,
            zz(0),
            zz(0),
            3 << 3 | 2,
            zz(2048),
            zz(0),
            zz(0),
            zz(2048),
            zz(-2048),
            zz(0),
            15,
        ]);
        let mut feat = vec![];
        field(2, &packed(&[0, 0, 1, 1, 2, 2]), &mut feat);
        feat.extend([3 << 3, 3]); // type = polygon
        field(4, &geom, &mut feat);
        let val = |s: &str| {
            let mut v = vec![];
            field(1, s.as_bytes(), &mut v);
            v
        };
        let mut water = vec![];
        field(1, b"water", &mut water);
        field(2, &feat, &mut water);
        for k in ["class", "name", "name:es"] {
            field(3, k.as_bytes(), &mut water);
        }
        for v in ["lake", "Lake Chapala", "Chapala"] {
            field(4, &val(v), &mut water);
        }
        water.extend([5 << 3, 0x80, 0x20]); // extent 4096
        let mut poi = vec![];
        field(1, b"poi", &mut poi);
        let mut tile = vec![];
        field(3, &poi, &mut tile);
        field(3, &water, &mut tile);

        let t = decode(&tile).unwrap();
        assert_eq!(t.layers.len(), 1);
        let f = t.layer("water").next().unwrap();
        assert_eq!(
            (f.kind, f.class.as_str(), f.name.as_deref()),
            (Kind::Polygon, "lake", Some("Chapala"))
        );
        assert_eq!(
            f.parts,
            [vec![
                (0.0, 0.0),
                (0.5, 0.0),
                (0.5, 0.5),
                (0.0, 0.5),
                (0.0, 0.0)
            ]]
        );
    }

    #[test]
    fn truncated_input_is_an_error_not_a_panic() {
        assert!(decode(&[0x1a, 0x05, 0x0a]).is_err());
        assert!(decode(&[]).unwrap().layers.is_empty());
    }
}
