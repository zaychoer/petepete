//! Parser subset `rrule` ringan & kalkulator jadwal sesi rutin WIB (UTC+7) -> UTC ISO-8601 (`PP-GRP-04`).
//!
//! Mendukung format standar yang digunakan di Petepete MVP:
//! - `FREQ=WEEKLY;BYDAY=TH` (atau `MO,TU,WE,TH,FR,SA,SU`)
//! - `FREQ=WEEKLY;INTERVAL=2;BYDAY=SA`
//! - `FREQ=MONTHLY;BYMONTHDAY=1` (1..=31, di-clamp ke hari terakhir bulan bila bulan lebih pendek)

const WIB_OFFSET_SECS: i64 = 7 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecurrenceRule {
    Weekly {
        /// 0 = Senin .. 6 = Minggu (ISO weekday - 1)
        weekday: u8,
        interval_weeks: u32,
    },
    Monthly {
        day_of_month: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleError {
    InvalidRrule(String),
    InvalidStartTime(String),
    InvalidLeadDays(i64),
}

impl std::fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScheduleError::InvalidRrule(s) => write!(f, "aturan pengulangan (rrule) tidak valid: {s}"),
            ScheduleError::InvalidStartTime(s) => {
                write!(f, "jam mulai WIB harus berformat HH:MM (ditemukan: {s})")
            }
            ScheduleError::InvalidLeadDays(d) => {
                write!(f, "lead_days ({d}) harus berada di antara 1 sampai 7 hari")
            }
        }
    }
}

impl std::error::Error for ScheduleError {}

pub fn parse_rrule(rrule: &str) -> Result<RecurrenceRule, ScheduleError> {
    let mut freq: Option<&str> = None;
    let mut byday: Option<&str> = None;
    let mut bymonthday: Option<u8> = None;
    let mut interval: u32 = 1;

    for part in rrule.trim().split(';') {
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once('=') else {
            return Err(ScheduleError::InvalidRrule(rrule.to_string()));
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = Some(v.trim()),
            "BYDAY" => byday = Some(v.trim()),
            "INTERVAL" => {
                interval = v
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| (1..=4).contains(&n))
                    .ok_or_else(|| ScheduleError::InvalidRrule(rrule.to_string()))?;
            }
            "BYMONTHDAY" => {
                bymonthday = Some(
                    v.trim()
                        .parse::<u8>()
                        .ok()
                        .filter(|&d| (1..=31).contains(&d))
                        .ok_or_else(|| ScheduleError::InvalidRrule(rrule.to_string()))?,
                );
            }
            _ => return Err(ScheduleError::InvalidRrule(rrule.to_string())),
        }
    }

    match freq.map(|s| s.to_ascii_uppercase()).as_deref() {
        Some("WEEKLY") => {
            let day_code = byday
                .map(|s| s.to_ascii_uppercase())
                .ok_or_else(|| ScheduleError::InvalidRrule(rrule.to_string()))?;
            let weekday = match day_code.as_str() {
                "MO" => 0,
                "TU" => 1,
                "WE" => 2,
                "TH" => 3,
                "FR" => 4,
                "SA" => 5,
                "SU" => 6,
                _ => return Err(ScheduleError::InvalidRrule(rrule.to_string())),
            };
            Ok(RecurrenceRule::Weekly {
                weekday,
                interval_weeks: interval,
            })
        }
        Some("MONTHLY") => {
            let dom = bymonthday.ok_or_else(|| ScheduleError::InvalidRrule(rrule.to_string()))?;
            Ok(RecurrenceRule::Monthly { day_of_month: dom })
        }
        _ => Err(ScheduleError::InvalidRrule(rrule.to_string())),
    }
}

pub fn parse_wib_time(hhmm: &str) -> Result<(u32, u32), ScheduleError> {
    let Some((h_s, m_s)) = hhmm.trim().split_once(':') else {
        return Err(ScheduleError::InvalidStartTime(hhmm.to_string()));
    };
    let h: u32 = h_s
        .parse()
        .map_err(|_| ScheduleError::InvalidStartTime(hhmm.to_string()))?;
    let m: u32 = m_s
        .parse()
        .map_err(|_| ScheduleError::InvalidStartTime(hhmm.to_string()))?;
    if h > 23 || m > 59 {
        return Err(ScheduleError::InvalidStartTime(hhmm.to_string()));
    }
    Ok((h, m))
}

/// Menghitung seluruh epoch UTC detik yang jatuh tempo dalam jendela `[now_utc, now_utc + lead_days]`
/// berdasarkan jadwal WIB + anchor `created_at_utc_secs` (untuk `INTERVAL=2`).
pub fn compute_due_occurrences_utc(
    rrule: &str,
    default_start_time_wib: &str,
    lead_days: i64,
    anchor_utc_secs: i64,
    now_utc_secs: i64,
) -> Result<Vec<i64>, ScheduleError> {
    if !(1..=7).contains(&lead_days) {
        return Err(ScheduleError::InvalidLeadDays(lead_days));
    }
    let rule = parse_rrule(rrule)?;
    let (hour_wib, min_wib) = parse_wib_time(default_start_time_wib)?;

    let window_end_utc = now_utc_secs + lead_days * 86_400;
    let start_day_wib = (now_utc_secs + WIB_OFFSET_SECS).div_euclid(86_400);
    let end_day_wib = (window_end_utc + WIB_OFFSET_SECS).div_euclid(86_400);
    let anchor_day_wib = (anchor_utc_secs + WIB_OFFSET_SECS).div_euclid(86_400);

    let mut out = Vec::new();
    for day in start_day_wib..=end_day_wib {
        let matches = match rule {
            RecurrenceRule::Weekly {
                weekday,
                interval_weeks,
            } => {
                // 1970-01-01 adalah Kamis (weekday = 3, di mana 0 = Senin .. 6 = Minggu)
                let wd = (day + 3).rem_euclid(7) as u8;
                if wd != weekday {
                    false
                } else if interval_weeks == 1 {
                    true
                } else {
                    // Selisih minggu kalender dari minggu anchor
                    let anchor_week = (anchor_day_wib + 3).div_euclid(7);
                    let cur_week = (day + 3).div_euclid(7);
                    (cur_week - anchor_week).rem_euclid(interval_weeks as i64) == 0
                }
            }
            RecurrenceRule::Monthly { day_of_month } => {
                let (y, m, d) = civil_from_days(day);
                let target_dom = day_of_month.min(days_in_month(y, m));
                d == target_dom
            }
        };

        if matches {
            let occ_wib_secs = day * 86_400 + (hour_wib as i64) * 3600 + (min_wib as i64) * 60;
            let occ_utc_secs = occ_wib_secs - WIB_OFFSET_SECS;
            if occ_utc_secs >= now_utc_secs && occ_utc_secs <= window_end_utc {
                out.push(occ_utc_secs);
            }
        }
    }

    Ok(out)
}

fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_weekly_biweekly_and_monthly_rrules() {
        assert_eq!(
            parse_rrule("FREQ=WEEKLY;BYDAY=TH"),
            Ok(RecurrenceRule::Weekly {
                weekday: 3,
                interval_weeks: 1
            })
        );
        assert_eq!(
            parse_rrule("FREQ=WEEKLY;INTERVAL=2;BYDAY=SA"),
            Ok(RecurrenceRule::Weekly {
                weekday: 5,
                interval_weeks: 2
            })
        );
        assert_eq!(
            parse_rrule("FREQ=MONTHLY;BYMONTHDAY=31"),
            Ok(RecurrenceRule::Monthly { day_of_month: 31 })
        );
        assert!(parse_rrule("FREQ=DAILY").is_err());
    }

    #[test]
    fn computes_weekly_thursday_20_00_wib_to_utc_inside_lead_window() {
        // 2026-12-15T05:00:00Z = Selasa, 15 Des 2026 12:00 WIB
        // Kamis, 17 Des 2026 20:00 WIB = 2026-12-17T13:00:00Z (H+2, masuk jendela lead_days=3!)
        let now_utc = 1_797_310_800; // 2026-12-15T05:00:00Z
        let expected_thu_utc = 1_797_512_400; // 2026-12-17T13:00:00Z
        let occs = compute_due_occurrences_utc(
            "FREQ=WEEKLY;BYDAY=TH",
            "20:00",
            3,
            now_utc,
            now_utc,
        )
        .unwrap();
        assert_eq!(occs, vec![expected_thu_utc]);
    }

    #[test]
    fn clamps_monthly_31st_to_february_28th() {
        // 2027-02-26T00:00:00Z (bukan tahun kabisat) -> 28 Feb 2027 19:00 WIB = 2027-02-28T12:00:00Z
        // Hari sejak 1970-01-01 ke 2027-02-26 = 20875 hari
        let feb_26_utc = 20_875 * 86_400;
        let feb_28_12utc = 20_877 * 86_400 + 12 * 3600;
        let occs = compute_due_occurrences_utc(
            "FREQ=MONTHLY;BYMONTHDAY=31",
            "19:00",
            3,
            feb_26_utc,
            feb_26_utc,
        )
        .unwrap();
        assert_eq!(occs, vec![feb_28_12utc]);
    }
}
