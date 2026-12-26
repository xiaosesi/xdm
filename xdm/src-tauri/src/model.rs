//! 数据模型：任务快照、状态码、分段算法、.tdmpart 断点文件。
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// 内部状态码（与原版两套表对齐：HTTP 5 = error，视频 5 = merging）
pub const ST_CONNECTING: u8 = 0;
pub const ST_DOWNLOADING: u8 = 1;
pub const ST_PAUSED: u8 = 2;
pub const ST_DONE: u8 = 3;
pub const ST_ERROR: u8 = 4;
pub const ST_MERGING: u8 = 5;
pub const ST_QUEUED: u8 = 6;

/// 分段阈值：小于 524,288 字节的文件不分段。
pub const SEGMENT_THRESHOLD: u64 = 524_288;

pub fn status_str(code: u8, video: bool) -> &'static str {
    match code {
        ST_CONNECTING => "connecting",
        ST_DOWNLOADING => "downloading",
        ST_PAUSED => "paused",
        ST_DONE => "done",
        ST_ERROR => "error",
        ST_MERGING => {
            if video {
                "merging"
            } else {
                "error"
            }
        }
        ST_QUEUED => "queued",
        _ => "error",
    }
}

#[allow(dead_code)]
pub fn status_code(s: &str, video: bool) -> u8 {
    match s {
        "connecting" => ST_CONNECTING,
        "downloading" => ST_DOWNLOADING,
        "paused" => ST_PAUSED,
        "done" => ST_DONE,
        "error" => ST_ERROR,
        "merging" => {
            if video {
                ST_MERGING
            } else {
                ST_ERROR
            }
        }
        "queued" => ST_QUEUED,
        _ => ST_ERROR,
    }
}

/// 内存里的分段（cur = 下一写入位置，end 含）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub cur: u64,
    pub done: bool,
}

/// .tdmpart 里持久化的段（没有 cur，与 README 的 5 字段一致）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartSegment {
    pub start: u64,
    pub end: u64,
    pub done: bool,
}

/// .tdmpart 文件内容：url / filename / total / connections / segments。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartFile {
    pub url: String,
    pub filename: String,
    pub total: u64,
    pub connections: u32,
    pub segments: Vec<PartSegment>,
}

impl PartFile {
    pub fn from_segments(
        url: &str,
        filename: &str,
        total: u64,
        connections: u32,
        segs: &[Segment],
    ) -> Self {
        PartFile {
            url: url.to_string(),
            filename: filename.to_string(),
            total,
            connections,
            segments: segs
                .iter()
                .map(|s| PartSegment {
                    start: s.start,
                    end: s.end,
                    done: s.done,
                })
                .collect(),
        }
    }

    pub fn valid(&self) -> bool {
        !self.segments.is_empty() && !self.filename.is_empty() && !self.url.is_empty()
    }
}

/// 新建分段表（README 伪代码）：
/// - 没有有效总长度 / total==0 / 范围请求不可用 → 单段 [0, U64_MAX]
/// - n = 1 if total < 524288 else max(1, connections)
/// - width = (total + n - 1) // n；逐段 [i*width, min(total-1, start+width-1)]
pub fn build_segments(total: Option<u64>, connections: u32, range_ok: bool) -> Vec<Segment> {
    let total = match total {
        Some(t) if t > 0 && range_ok => t,
        other => {
            // 无总长度或范围不可用：单段。若知道长度（但服务器不支持 Range），
            // end 取 total-1 仅用于绘制进度条与边界判断，请求时不带 Range 头。
            let end = match other {
                Some(t) if t > 0 => t - 1,
                _ => u64::MAX,
            };
            return vec![Segment {
                start: 0,
                end,
                cur: 0,
                done: false,
            }];
        }
    };
    let n = if total < SEGMENT_THRESHOLD {
        1u64
    } else {
        (connections.max(1)) as u64
    };
    let width = (total + n - 1) / n;
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        let start = i * width;
        if start >= total {
            break;
        }
        let end = (total - 1).min(start + width - 1);
        out.push(Segment {
            start,
            end,
            cur: start,
            done: false,
        });
    }
    out
}

/// 从 .tdmpart 恢复：`cur = end + 1 if done and end != U64_MAX else start`。
pub fn restore_segments(part: &PartFile) -> Vec<Segment> {
    part.segments
        .iter()
        .map(|s| {
            let cur = if s.done && s.end != u64::MAX {
                s.end.saturating_add(1)
            } else {
                s.start
            };
            Segment {
                start: s.start,
                end: s.end,
                cur,
                done: s.done,
            }
        })
        .collect()
}

/// `download_list` / `task:update` / `progress:init` 的 Snapshot 载荷。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: u64,
    pub kind: String,
    pub url: String,
    pub dir: String,
    pub filename: String,
    pub filepath: String,
    pub title: String,
    pub status: String,
    pub error: Option<String>,
    pub progress: f64,
    pub downloaded: u64,
    pub total: u64,
    pub speed: u64,
    pub bytes: u64,
    pub segments: Option<Vec<Segment>>,
    pub connections: u32,
    pub headers: Option<HashMap<String, String>>,
    pub max_rate: u64,
    pub format_selector: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_below_is_single_segment() {
        let s = build_segments(Some(524_287), 8, true);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].start, s[0].end), (0, 524_286));
        assert!(!s[0].done);
    }

    #[test]
    fn threshold_at_splits_into_eight() {
        let s = build_segments(Some(524_288), 8, true);
        assert_eq!(s.len(), 8);
        for (i, seg) in s.iter().enumerate() {
            assert_eq!(seg.start, i as u64 * 65_536);
            assert_eq!(seg.end, seg.start + 65_535);
            assert_eq!(seg.cur, seg.start);
        }
    }

    #[test]
    fn uneven_total_covers_every_byte_once() {
        let s = build_segments(Some(1_000_003), 8, true);
        assert_eq!(s.len(), 8);
        assert_eq!(s[0].start, 0);
        assert_eq!(s.last().unwrap().end, 1_000_002);
        for w in s.windows(2) {
            assert_eq!(w[0].end + 1, w[1].start);
        }
    }

    #[test]
    fn zero_or_unknown_total_single_unbounded() {
        for t in [None, Some(0)] {
            let s = build_segments(t, 8, true);
            assert_eq!(s.len(), 1);
            assert_eq!(s[0].end, u64::MAX);
        }
        // 服务器忽略 Range：即使知道长度也单段
        let s = build_segments(Some(10_000), 8, false);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].start, s[0].end), (0, 9_999));
    }

    #[test]
    fn restore_formula() {
        let part = PartFile {
            url: "https://e/x".into(),
            filename: "x.bin".into(),
            total: 300,
            connections: 3,
            segments: vec![
                PartSegment { start: 0, end: 99, done: true },
                PartSegment { start: 100, end: 199, done: false },
                PartSegment { start: 200, end: u64::MAX, done: true },
            ],
        };
        let r = restore_segments(&part);
        assert_eq!(r[0].cur, 100);
        assert_eq!(r[1].cur, 100);
        assert_eq!(r[2].cur, 200); // done 且 end==MAX → start
    }

    #[test]
    fn status_strings() {
        assert_eq!(status_str(ST_MERGING, true), "merging");
        assert_eq!(status_str(ST_MERGING, false), "error");
        assert_eq!(status_str(ST_QUEUED, false), "queued");
        assert_eq!(status_str(ST_ERROR, true), "error");
    }

    #[test]
    fn snapshot_uses_camel_case_keys() {
        let s = Snapshot {
            id: 7,
            kind: "http".into(),
            filename: "a.bin".into(),
            max_rate: 1024,
            format_selector: String::new(),
            ..Default::default()
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["id"], 7);
        assert!(v.get("maxRate").is_some());
        assert!(v.get("max_rate").is_none());
        assert!(v.get("formatSelector").is_some());
        assert!(v["error"].is_null());
        assert!(v["segments"].is_null());
    }
}