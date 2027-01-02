use std::io::{self, Read, Write};

const BLOCK: usize = 512;
const OCTAL_SIZE_LIMIT: u64 = 0o77777777777;

fn write_octal(field: &mut [u8], value: u64) {
    let width = field.len() - 1;
    let text = format!("{value:0width$o}");
    field[..width].copy_from_slice(&text.as_bytes()[text.len() - width..]);
}

fn sum_header(header: &[u8; BLOCK]) -> u64 {
    header
        .iter()
        .enumerate()
        .map(|(index, byte)| match index {
            148..156 => u64::from(b' '),
            _ => u64::from(*byte),
        })
        .sum()
}

fn write_header(out: &mut impl Write, name: &str, size: u64, kind: u8) -> io::Result<()> {
    let mut header = [0u8; BLOCK];
    let length = name.floor_char_boundary(100);
    header[..length].copy_from_slice(&name.as_bytes()[..length]);
    write_octal(&mut header[100..108], 0o600);
    write_octal(&mut header[108..116], 0);
    write_octal(&mut header[116..124], 0);
    write_octal(&mut header[124..136], size.min(OCTAL_SIZE_LIMIT));
    write_octal(&mut header[136..148], 0);
    header[156] = kind;
    header[257..265].copy_from_slice(b"ustar\x0000");
    let sum = sum_header(&header);
    write_octal(&mut header[148..155], sum);
    header[155] = b' ';
    out.write_all(&header)
}

fn write_padding(out: &mut impl Write, size: u64) -> io::Result<()> {
    let over = (size % BLOCK as u64) as usize;
    if over == 0 {
        return Ok(());
    }
    out.write_all(&[0u8; BLOCK][over..])
}

fn format_pax_record(key: &str, value: &str) -> String {
    let body = format!(" {key}={value}\n");
    let mut length = body.len() + 1;
    while length != body.len() + length.to_string().len() {
        length = body.len() + length.to_string().len();
    }
    format!("{length}{body}")
}

fn write_pax_header(out: &mut impl Write, name: &str, size: u64) -> io::Result<()> {
    let mut records = String::new();
    if name.len() > 100 || !name.is_ascii() {
        records.push_str(&format_pax_record("path", name));
    }
    if size > OCTAL_SIZE_LIMIT {
        records.push_str(&format_pax_record("size", &size.to_string()));
    }
    if records.is_empty() {
        return Ok(());
    }
    write_header(out, "pax", records.len() as u64, b'x')?;
    out.write_all(records.as_bytes())?;
    write_padding(out, records.len() as u64)
}

pub(super) fn append_entry(
    out: &mut impl Write,
    name: &str,
    size: u64,
    content: &mut impl Read,
) -> io::Result<()> {
    write_pax_header(out, name, size)?;
    write_header(out, name, size, b'0')?;
    let copied = io::copy(&mut content.take(size), out)?;
    if copied != size {
        return Err(io::Error::other("a file changed while it was read"));
    }
    write_padding(out, size)
}

pub(super) fn finish_archive(out: &mut impl Write) -> io::Result<()> {
    out.write_all(&[0u8; BLOCK * 2])
}

pub(super) struct Header {
    pub name: String,
    pub size: u64,
    pub kind: u8,
}

#[derive(Default)]
pub(super) struct PaxValues {
    pub path: Option<String>,
    pub size: Option<u64>,
}

fn cut_at_zero(field: &[u8]) -> &[u8] {
    let end = field.iter().position(|byte| *byte == 0);
    &field[..end.unwrap_or(field.len())]
}

fn read_text_field(field: &[u8]) -> Option<String> {
    String::from_utf8(cut_at_zero(field).to_vec()).ok()
}

fn read_octal(field: &[u8]) -> Option<u64> {
    let text = read_text_field(field)?;
    u64::from_str_radix(text.trim(), 8).ok()
}

fn damaged() -> io::Error {
    io::Error::other("the archive is damaged")
}

pub(super) fn read_header(input: &mut impl Read) -> io::Result<Option<Header>> {
    let mut block = [0u8; BLOCK];
    input.read_exact(&mut block)?;
    if block.iter().all(|byte| *byte == 0) {
        return Ok(None);
    }
    if read_octal(&block[148..156]) != Some(sum_header(&block)) {
        return Err(damaged());
    }
    let short_name = String::from_utf8_lossy(cut_at_zero(&block[..100])).into_owned();
    let prefix = read_text_field(&block[345..500]).ok_or_else(damaged)?;
    let name = match prefix.is_empty() {
        true => short_name,
        false => format!("{prefix}/{short_name}"),
    };
    Ok(Some(Header {
        name,
        size: read_octal(&block[124..136]).ok_or_else(damaged)?,
        kind: block[156],
    }))
}

pub(super) fn skip_padding(input: &mut impl Read, size: u64) -> io::Result<()> {
    let over = (size % BLOCK as u64) as usize;
    if over == 0 {
        return Ok(());
    }
    input.read_exact(&mut [0u8; BLOCK][over..])
}

pub(super) fn read_pax_values(input: &mut impl Read, size: u64) -> io::Result<PaxValues> {
    if size > 65_536 {
        return Err(damaged());
    }
    let mut bytes = vec![0u8; size as usize];
    input.read_exact(&mut bytes)?;
    skip_padding(input, size)?;
    let mut rest = String::from_utf8(bytes).map_err(|_| damaged())?;
    let mut values = PaxValues::default();
    while !rest.is_empty() {
        let (length, _) = rest.split_once(' ').ok_or_else(damaged)?;
        let total: usize = length.parse().map_err(|_| damaged())?;
        let record = rest
            .get(length.len() + 1..total.saturating_sub(1))
            .ok_or_else(damaged)?;
        let (key, value) = record.split_once('=').ok_or_else(damaged)?;
        match key {
            "path" => values.path = Some(value.to_string()),
            "size" => values.size = Some(value.parse().map_err(|_| damaged())?),
            "linkpath" => return Err(damaged()),
            _ => {}
        }
        rest = rest.get(total..).ok_or_else(damaged)?.to_string();
    }
    Ok(values)
}
