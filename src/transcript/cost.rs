use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::reader::for_each_line;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub cache_write: u64,
    pub cache_read: u64,
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Copy)]
struct Price {
    input: f64,
    write_5m: f64,
    write_1h: f64,
    read: f64,
    output: f64,
}

struct Reply {
    model: String,
    input: u64,
    output: u64,
    write_5m: u64,
    write_1h: u64,
    read: u64,
    is_fast: bool,
}

pub fn count_usage(paths: &[&Path]) -> Usage {
    let mut replies = HashMap::new();
    let mut unnamed = Vec::new();
    for path in paths {
        for file in std::iter::once(path.to_path_buf()).chain(list_subagent_files(path)) {
            collect_replies(&file, &mut replies, &mut unnamed);
        }
    }
    let mut usage = Usage::default();
    for reply in replies.values().chain(&unnamed) {
        add_reply(&mut usage, reply);
    }
    usage
}

fn list_subagent_files(transcript: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(transcript.with_extension("").join("subagents")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .collect()
}

fn collect_replies(path: &Path, replies: &mut HashMap<String, Reply>, unnamed: &mut Vec<Reply>) {
    let _ = for_each_line(path, &mut |line| {
        let Some((id, reply)) = parse_reply(line) else {
            return true;
        };
        match id {
            Some(id) => {
                replies.insert(id, reply);
            }
            None => unnamed.push(reply),
        }
        true
    });
}

fn parse_reply(line: &[u8]) -> Option<(Option<String>, Reply)> {
    let text = std::str::from_utf8(line).ok()?;
    if !text.contains("\"usage\"") {
        return None;
    }
    let value: Value = serde_json::from_str(text).ok()?;
    if value["type"] != "assistant" {
        return None;
    }
    let message = &value["message"];
    let usage = message["usage"].as_object()?;
    let count = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
    let write_total = count("cache_creation_input_tokens");
    let write_1h = message["usage"]["cache_creation"]["ephemeral_1h_input_tokens"]
        .as_u64()
        .unwrap_or(0)
        .min(write_total);
    let reply = Reply {
        model: message["model"].as_str().unwrap_or("").to_string(),
        input: count("input_tokens"),
        output: count("output_tokens"),
        write_5m: write_total - write_1h,
        write_1h,
        read: count("cache_read_input_tokens"),
        is_fast: message["usage"]["speed"] == "fast",
    };
    Some((message["id"].as_str().map(str::to_string), reply))
}

fn add_reply(usage: &mut Usage, reply: &Reply) {
    usage.input += reply.input;
    usage.output += reply.output;
    usage.cache_write += reply.write_5m + reply.write_1h;
    usage.cache_read += reply.read;
    let prompt = reply.input + reply.write_5m + reply.write_1h + reply.read;
    let Some(price) = find_price(&reply.model, prompt) else {
        return;
    };
    let per_million = reply.input as f64 * price.input
        + reply.write_5m as f64 * price.write_5m
        + reply.write_1h as f64 * price.write_1h
        + reply.read as f64 * price.read
        + reply.output as f64 * price.output;
    let speed_factor = if reply.is_fast { 2.0 } else { 1.0 };
    *usage.cost_usd.get_or_insert(0.0) += per_million * speed_factor / 1_000_000.0;
}

fn find_price(model: &str, prompt_tokens: u64) -> Option<Price> {
    let price = |input, write_5m, write_1h, read, output| {
        Some(Price {
            input,
            write_5m,
            write_1h,
            read,
            output,
        })
    };
    let (family, major, minor) = parse_model_version(model)?;
    match (family, major, minor) {
        ("fable" | "mythos", 5, 2) => price(8.0, 10.0, 16.0, 0.2, 40.0),
        ("fable" | "mythos", 5, 1) => price(10.0, 12.5, 20.0, 0.25, 50.0),
        ("fable" | "mythos", 5, 0) => price(10.0, 12.5, 20.0, 1.0, 50.0),
        ("opus", 5, 5 | 6) => price(4.0, 5.0, 8.0, 0.2, 20.0),
        ("opus", 5, 0) | ("opus", 4, 5..=8) => price(5.0, 6.25, 10.0, 0.5, 25.0),
        ("opus", 4, 0 | 1) => price(15.0, 18.75, 30.0, 1.5, 75.0),
        ("sonnet", 5, 5 | 6) => price(2.0, 2.5, 4.0, 0.1, 10.0),
        ("sonnet", 5, 0) => price(2.0, 2.5, 4.0, 0.2, 10.0),
        ("sonnet", 4, 0 | 5 | 6) => price(3.0, 3.75, 6.0, 0.3, 15.0),
        ("haiku", 5, 5) if prompt_tokens > 100_000 => price(0.5, 0.625, 1.0, 0.05, 2.5),
        ("haiku", 5, 5) => price(0.1, 0.125, 0.2, 0.01, 0.5),
        ("haiku", 4, 5) => price(1.0, 1.25, 2.0, 0.1, 5.0),
        _ => None,
    }
}

fn parse_model_version(model: &str) -> Option<(&str, u32, u32)> {
    let mut parts = model
        .strip_prefix("claude-")?
        .split(|letter: char| !letter.is_ascii_alphanumeric());
    let family = parts.next()?;
    let major = parts.next()?.parse().ok()?;
    let minor = parts
        .next()
        .filter(|part| part.len() <= 2)
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    Some((family, major, minor))
}

pub fn describe_usage(usage: &Usage) -> String {
    let total = usage.input + usage.output + usage.cache_write + usage.cache_read;
    let tokens = match total {
        ..1_000 => format!("{total} tokens"),
        1_000..999_950 => format!("{:.1}k tokens", total as f64 / 1_000.0),
        _ => format!("{:.1}M tokens", total as f64 / 1_000_000.0),
    };
    match usage.cost_usd {
        None => tokens,
        Some(cost) if cost > 0.0 && cost < 0.005 => format!("{tokens}, under $0.01"),
        Some(cost) => format!("{tokens}, about ${cost:.2}"),
    }
}
