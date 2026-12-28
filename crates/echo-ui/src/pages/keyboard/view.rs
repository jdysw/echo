//! 把 [`KeyboardSummary`] 整理成界面要的样子（纯函数，可单元测试）。

use std::collections::HashMap;

use echo_core::config::KeyboardLayout;
use echo_core::convert;
use echo_core::daytime::{self, DayStart, TimeZone};
use echo_core::stats::{KeyboardSummary, heat_level};
use time::{Date, Duration};

use super::layout::{self, Zone};

/// 分段控件的三个期间（顺序与 `KeyboardData.period` 一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Week,
    Month,
}

impl Period {
    pub fn from_index(i: i32) -> Self {
        match i {
            1 => Period::Week,
            2 => Period::Month,
            _ => Period::Today,
        }
    }

    /// 换算文案里替换「今天」的词
    fn word(self) -> &'static str {
        match self {
            Period::Today => "今天",
            Period::Week => "本周",
            Period::Month => "这个月",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyView {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: &'static str,
    pub level: i32,
    pub tip: String,
    pub numpad: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShortcutView {
    pub keys: Vec<String>,
    pub count: String,
    /// 相对第一名（0–1）
    pub value: f32,
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HourView {
    /// 相对最忙那个小时（0–1）
    pub value: f32,
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MouseView {
    pub clicks: i64,
    pub lclick: i64,
    pub rclick: i64,
    pub mclick: i64,
    pub scroll: i64,
    pub distance: f32,
    pub distance_decimals: i32,
    pub distance_unit: &'static str,
    pub clicks_line: String,
    pub scroll_line: String,
    pub distance_line: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardView {
    pub has_data: bool,
    pub range_label: String,
    pub total_keys: i64,
    pub keys_line: String,
    pub board_width: f32,
    pub board_width_compact: f32,
    pub board_height: f32,
    pub collapsible_numpad: bool,
    pub keys: Vec<KeyView>,
    /// 「最常按 空格 · 18.2%」；没有按键时为空
    pub top_key: String,
    /// 紧凑配列下未在当前键位图显示的按键说明；没有时为空
    pub unmapped_note: String,
    pub shortcuts: Vec<ShortcutView>,
    pub hours: Vec<HourView>,
    /// 「最忙 21:00–22:00」；没有按键时为空
    pub peak_hour: String,
    pub mouse: MouseView,
}

fn md(d: Date) -> String {
    format!("{}月{}日", u8::from(d.month()), d.day())
}

pub fn range_label(period: Period, first: Date, last: Date) -> String {
    match period {
        Period::Today => format!("今天 · {}", md(first)),
        Period::Week => format!("本周 · {} – {}", md(first), md(last)),
        Period::Month => format!("{} 年 {} 月", first.year(), u8::from(first.month())),
    }
}

/// 占比：一位小数（`3.2%`），太小时 `<0.1%`。
pub fn percent(share: f64) -> String {
    let p = share * 100.0;
    if p <= 0.0 {
        "0%".to_string()
    } else if p < 0.1 {
        "<0.1%".to_string()
    } else {
        let s = format!("{p:.1}");
        format!("{}%", s.strip_suffix(".0").unwrap_or(&s))
    }
}

/// 鼠标距离：< 1 km 用米（整数），否则公里（一位小数）。
fn distance(mm: i64) -> (f32, i32, &'static str) {
    let m = mm.max(0) as f64 / 1000.0;
    if m < 1000.0 {
        (m.floor() as f32, 0, "m")
    } else {
        ((m / 1000.0) as f32, 1, "km")
    }
}

/// 换算文案默认是按「今天」写的，周 / 月视图换成对应的词。
fn retime(line: String, period: Period) -> String {
    if period == Period::Today {
        line
    } else {
        line.replacen("今天", period.word(), 1)
    }
}

fn hour_range(h: usize) -> String {
    format!("{h}:00–{}:00", h + 1)
}

/// 时间线回放的单个时间切片（按日视图为 24 小时，按周/月视图为逐日）。
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineSlice {
    pub label: String,
    pub total: i64,
    /// 相对本周期最忙切片的归一化高度（0.0–1.0），用于时间轴背景波形
    pub density: f32,
    pub keys: Vec<(u16, i64)>,
}

/// 将一组 `(vk, count)` 映射为指定配列的热力图键帽、最常按键提示与未映射按键提示。
pub fn build_heatmap_keys(
    layout_kind: KeyboardLayout,
    key_counts: &[(u16, i64)],
) -> (Vec<KeyView>, String, String) {
    let spec = layout::spec(layout_kind);
    let key_total: i64 = key_counts.iter().map(|(_, c)| *c).sum();
    let count_of = |vks: &[u16]| -> i64 {
        key_counts
            .iter()
            .filter(|(vk, _)| vks.contains(vk))
            .map(|(_, c)| *c)
            .sum()
    };
    let counts: Vec<i64> = spec.keys.iter().map(|k| count_of(k.vks)).collect();
    let mapped_total: i64 = counts.iter().sum();
    let unmapped_keys = (key_total - mapped_total).max(0);
    let max = counts.iter().copied().max().unwrap_or(0);
    let keys = spec
        .keys
        .iter()
        .zip(&counts)
        .map(|(def, &count)| {
            let share = if key_total > 0 {
                count as f64 / key_total as f64
            } else {
                0.0
            };
            let tip = if def.vks.is_empty() {
                format!("{} · 计入主键盘 Enter", def.name)
            } else {
                format!(
                    "{} · {} 次 · {}",
                    def.name,
                    convert::format_count(count),
                    percent(share)
                )
            };
            KeyView {
                x: def.x,
                y: def.y,
                w: def.w,
                h: def.h,
                label: def.label,
                level: i32::from(heat_level(count, max)),
                tip,
                numpad: def.zone == Zone::Numpad,
            }
        })
        .collect();

    let top_key = spec
        .keys
        .iter()
        .zip(&counts)
        .filter(|(_, c)| **c > 0)
        .max_by_key(|(_, c)| **c)
        .map(|(def, &c)| {
            format!(
                "最常按 {} · {}",
                def.name,
                percent(c as f64 / key_total.max(1) as f64)
            )
        })
        .unwrap_or_default();

    let unmapped_note = if unmapped_keys > 0 {
        format!(
            "另有 {} 次未在当前配列显示的按键",
            convert::format_count(unmapped_keys)
        )
    } else {
        String::new()
    };

    (keys, top_key, unmapped_note)
}

/// 将 `key_hour` 明细按当前周期切分成有序时间片（日：24 小时；周/月：逐日）。
pub fn build_timeline(
    period: Period,
    first: Date,
    last: Date,
    day_start: DayStart,
    tz: &dyn TimeZone,
    series: &[(i64, u16, i64)],
) -> Vec<TimelineSlice> {
    match period {
        Period::Today => {
            let start_h = usize::from(day_start.hour % 24);
            let mut buckets: Vec<HashMap<u16, i64>> = vec![HashMap::new(); 24];
            for &(hour_ts, vk, count) in series {
                if count <= 0 {
                    continue;
                }
                let h = usize::from(daytime::local_hour(hour_ts, tz));
                let idx = (h + 24 - start_h) % 24;
                *buckets[idx].entry(vk).or_default() += count;
            }
            let totals: Vec<i64> = buckets.iter().map(|m| m.values().sum()).collect();
            let max_total = totals.iter().copied().max().unwrap_or(0);
            buckets
                .into_iter()
                .zip(totals)
                .enumerate()
                .map(|(i, (m, total))| {
                    let h = (start_h + i) % 24;
                    let density = if max_total > 0 {
                        total as f32 / max_total as f32
                    } else {
                        0.0
                    };
                    TimelineSlice {
                        label: format!("{h:02}:00"),
                        total,
                        density,
                        keys: m.into_iter().collect(),
                    }
                })
                .collect()
        }
        Period::Week | Period::Month => {
            let mut days = Vec::new();
            let mut d = first;
            while d <= last {
                days.push(d);
                let Some(next) = d.checked_add(Duration::days(1)) else {
                    break;
                };
                d = next;
            }
            let mut buckets: Vec<HashMap<u16, i64>> = vec![HashMap::new(); days.len()];
            for &(hour_ts, vk, count) in series {
                if count <= 0 {
                    continue;
                }
                let day = daytime::logical_day(hour_ts, day_start, tz);
                if let Ok(idx) = days.binary_search(&day) {
                    *buckets[idx].entry(vk).or_default() += count;
                }
            }
            let totals: Vec<i64> = buckets.iter().map(|m| m.values().sum()).collect();
            let max_total = totals.iter().copied().max().unwrap_or(0);
            buckets
                .into_iter()
                .zip(totals)
                .zip(days)
                .map(|((m, total), day)| {
                    let density = if max_total > 0 {
                        total as f32 / max_total as f32
                    } else {
                        0.0
                    };
                    TimelineSlice {
                        label: md(day),
                        total,
                        density,
                        keys: m.into_iter().collect(),
                    }
                })
                .collect()
        }
    }
}

/// 生成时间线第 `index` 帧的热力图键帽、最常按键、未映射说明与状态文案。
pub fn timeline_frame(
    layout_kind: KeyboardLayout,
    slices: &[TimelineSlice],
    index: usize,
    cumulative: bool,
) -> (Vec<KeyView>, String, String, String) {
    if slices.is_empty() {
        let (keys, top, unmapped) = build_heatmap_keys(layout_kind, &[]);
        return (keys, top, unmapped, String::new());
    }
    let idx = index.min(slices.len() - 1);
    let (counts, status) = if cumulative {
        let mut acc: HashMap<u16, i64> = HashMap::new();
        let mut total = 0i64;
        for slice in &slices[..=idx] {
            total += slice.total;
            for &(vk, c) in &slice.keys {
                *acc.entry(vk).or_default() += c;
            }
        }
        let status = format!(
            "截至 {} · {} 次按键",
            slices[idx].label,
            convert::format_count(total)
        );
        (acc.into_iter().collect::<Vec<_>>(), status)
    } else {
        let slice = &slices[idx];
        let status = format!(
            "{} · {} 次按键",
            slice.label,
            convert::format_count(slice.total)
        );
        (slice.keys.clone(), status)
    };
    let (keys, top, unmapped) = build_heatmap_keys(layout_kind, &counts);
    (keys, top, unmapped, status)
}

pub fn build(
    period: Period,
    layout_kind: KeyboardLayout,
    today: Date,
    first: Date,
    last: Date,
    s: &KeyboardSummary,
) -> KeyboardView {
    let spec = layout::spec(layout_kind);
    let raw_keys: Vec<(u16, i64)> = s.keys.iter().map(|k| (k.vk, k.count)).collect();
    let key_total: i64 = raw_keys.iter().map(|(_, c)| *c).sum();
    let (keys, top_key, unmapped_note) = build_heatmap_keys(layout_kind, &raw_keys);

    let top_shortcut = s.shortcuts.first().map_or(0, |x| x.1).max(1);
    let shortcut_total: i64 = s
        .shortcuts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(_, n)| *n)
        .sum();
    let shortcuts = s
        .shortcuts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(combo, n)| {
            let share = if shortcut_total > 0 {
                *n as f64 / shortcut_total as f64
            } else {
                0.0
            };
            ShortcutView {
                // 较长的组合用单个键帽，避免窄卡片内挤压次数和横条。
                keys: if combo.len() > 12 || combo.matches('+').count() > 2 {
                    vec![combo.clone()]
                } else {
                    combo.split('+').map(str::to_string).collect()
                },
                count: convert::format_count(*n),
                value: (*n as f64 / top_shortcut as f64) as f32,
                tip: format!(
                    "{combo} · {} 次 · 占全部快捷键 {}",
                    convert::format_count(*n),
                    percent(share)
                ),
            }
        })
        .collect();

    let hour_max = s.hourly.iter().copied().max().unwrap_or(0);
    let hours = s
        .hourly
        .iter()
        .enumerate()
        .map(|(h, &n)| HourView {
            value: if hour_max > 0 {
                (n as f64 / hour_max as f64) as f32
            } else {
                0.0
            },
            tip: format!("{} · {} 次", hour_range(h), convert::format_count(n)),
        })
        .collect();
    let peak_hour = if hour_max > 0 {
        let h = s.hourly.iter().position(|&n| n == hour_max).unwrap_or(0);
        format!("最忙 {}", hour_range(h))
    } else {
        String::new()
    };

    let m = &s.mouse;
    let (dist, dist_dec, dist_unit) = distance(m.mouse_mm);
    let mouse = MouseView {
        clicks: m.clicks(),
        lclick: m.lclick,
        rclick: m.rclick,
        mclick: m.mclick,
        scroll: m.scroll,
        distance: dist,
        distance_decimals: dist_dec,
        distance_unit: dist_unit,
        clicks_line: retime(convert::pick_clicks(m.clicks(), today), period),
        scroll_line: retime(convert::pick_scroll(m.scroll, today), period),
        distance_line: retime(convert::pick_mouse(m.mouse_mm, today), period),
    };

    let total_keys = s.total_keys;
    KeyboardView {
        has_data: s.imported.days > 0
            || s.shortcuts.iter().any(|(_, n)| *n > 0)
            || total_keys > 0
            || key_total > 0
            || m.clicks() > 0
            || m.scroll > 0
            || m.mouse_mm > 0,
        range_label: range_label(period, first, last),
        total_keys,
        keys_line: retime(convert::pick_keys(total_keys, today), period),
        board_width: spec.width,
        board_width_compact: spec.width_without_numpad.unwrap_or(spec.width),
        board_height: spec.height,
        collapsible_numpad: spec.width_without_numpad.is_some(),
        keys,
        top_key,
        unmapped_note,
        shortcuts,
        hours,
        peak_hour,
        mouse,
    }
}
