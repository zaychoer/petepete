//! Handler Cron Trigger *catch-up* (`"5 */6 * * *"` UTC) untuk generasi sesi rutin (`PP-GRP-04`).
//! Idempoten lewat `UNIQUE(schedule_id, starts_at)` + `INSERT ... ON CONFLICT DO NOTHING`.

use serde::Deserialize;
use settlement_core::schedule::compute_due_occurrences_utc;
use worker::Env;

use crate::{
    db::{bind_rupiah, format_iso8601_utc, new_id, now_iso8601_utc, random_token_b64url},
    error::ApiError,
    routes::schedules::CostTemplateItem,
};

#[derive(Deserialize)]
struct ActiveScheduleRow {
    id: String,
    group_id: String,
    name: String,
    rrule: String,
    default_start_time: String,
    cost_template_json: String,
    lead_days: i64,
    created_at: String,
    host_member_id: String,
}

#[derive(Deserialize)]
struct InsertedSessionRow {
    id: String,
}

#[derive(Deserialize)]
struct SeedParticipantRow {
    member_id: String,
    weight_centi: i64,
}

pub fn parse_iso8601_utc_to_unix(ts: &str) -> i64 {
    // Format `YYYY-MM-DDTHH:MM:SSZ`
    let b = ts.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let y: i64 = ts[0..4].parse().unwrap_or(1970);
    let m: i64 = ts[5..7].parse().unwrap_or(1);
    let d: i64 = ts[8..10].parse().unwrap_or(1);
    let hh: i64 = ts[11..13].parse().unwrap_or(0);
    let mm: i64 = ts[14..16].parse().unwrap_or(0);
    let ss: i64 = ts[17..19].parse().unwrap_or(0);

    // Howard Hinnant inverse civil -> days since 1970-01-01
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    days * 86_400 + hh * 3600 + mm * 60 + ss
}

fn d1_rupiah_js(amount: i64) -> Result<worker::wasm_bindgen::JsValue, ApiError> {
    match bind_rupiah(amount)? {
        worker::d1::D1Type::Integer(v) => Ok(v.into()),
        worker::d1::D1Type::Real(v) => Ok(v.into()),
        _ => Ok(0i32.into()),
    }
}

pub async fn generate_due_recurring_sessions(
    env: &Env,
    now_utc_secs: i64,
) -> Result<usize, ApiError> {
    let db = env.d1("DB")?;

    let schedules: Vec<ActiveScheduleRow> = db
        .prepare(
            "SELECT sc.id, sc.group_id, sc.name, sc.rrule, sc.default_start_time,
                    sc.cost_template_json, sc.lead_days, sc.created_at,
                    gm.id AS host_member_id
             FROM schedules sc
             JOIN groups g ON g.id = sc.group_id
             JOIN group_members gm ON gm.group_id = g.id AND gm.role = 'host' AND gm.is_active = 1
             WHERE sc.active = 1 AND g.status = 'active'",
        )
        .all()
        .await?
        .results()?;

    let mut created_total = 0usize;
    let now_str = now_iso8601_utc();

    for sc in schedules {
        let anchor_secs = parse_iso8601_utc_to_unix(&sc.created_at);
        let due_list = match compute_due_occurrences_utc(
            &sc.rrule,
            &sc.default_start_time,
            sc.lead_days,
            anchor_secs,
            now_utc_secs,
        ) {
            Ok(list) => list,
            Err(_) => continue,
        };

        let cost_templates =
            serde_json::from_str::<Vec<CostTemplateItem>>(&sc.cost_template_json)
                .unwrap_or_default();

        for occ_utc in due_list {
            let starts_at = format_iso8601_utc(occ_utc);
            let candidate_id = new_id("ses")?;
            let rsvp_token = random_token_b64url(24)?;

            // Klaim idempoten: hanya mengembalikan row jika benar-benar sesi baru dibuat
            let inserted: Option<InsertedSessionRow> = db
                .prepare(
                    "INSERT INTO sessions (id, group_id, schedule_id, title, starts_at, status, rsvp_token, rsvp_version, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, 'draft', ?6, 1, ?7)
                     ON CONFLICT(schedule_id, starts_at) WHERE schedule_id IS NOT NULL DO NOTHING
                     RETURNING id",
                )
                .bind(&[
                    candidate_id.into(),
                    sc.group_id.clone().into(),
                    sc.id.clone().into(),
                    sc.name.clone().into(),
                    starts_at.into(),
                    rsvp_token.into(),
                    now_str.clone().into(),
                ])?
                .first(None)
                .await?;

            let Some(new_sess) = inserted else {
                continue;
            };
            created_total += 1;

            // Ambil daftar peserta dari sesi sebelumnya pada jadwal ini (fallback: semua anggota aktif grup)
            let prev_participants: Vec<SeedParticipantRow> = db
                .prepare(
                    "SELECT sp.member_id, sp.weight_centi
                     FROM session_participants sp
                     JOIN group_members gm ON gm.id = sp.member_id
                     WHERE sp.session_id = (
                         SELECT id FROM sessions
                         WHERE schedule_id = ?1 AND id != ?2
                         ORDER BY starts_at DESC LIMIT 1
                     ) AND gm.is_active = 1",
                )
                .bind(&[sc.id.clone().into(), new_sess.id.clone().into()])?
                .all()
                .await?
                .results()?;

            let seed_participants = if prev_participants.is_empty() {
                db.prepare(
                    "SELECT id AS member_id, default_weight_centi AS weight_centi
                     FROM group_members
                     WHERE group_id = ?1 AND is_active = 1",
                )
                .bind(&[sc.group_id.clone().into()])?
                .all()
                .await?
                .results()?
            } else {
                prev_participants
            };

            let mut batch_stmts = Vec::new();
            for item in &cost_templates {
                let cid = new_id("cst")?;
                let qty = item.quantity.max(1);
                let total = qty.saturating_mul(item.unit_price.max(0));
                batch_stmts.push(
                    db.prepare(
                        "INSERT INTO cost_items (id, session_id, category, label, quantity, unit_price, total_amount, paid_by_member_id, scope, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'all', ?9)",
                    )
                    .bind(&[
                        cid.into(),
                        new_sess.id.clone().into(),
                        item.category.trim().into(),
                        item.label.trim().into(),
                        (qty as i32).into(),
                        d1_rupiah_js(item.unit_price.max(0))?,
                        d1_rupiah_js(total)?,
                        sc.host_member_id.clone().into(),
                        now_str.clone().into(),
                    ])?,
                );
            }

            for p in &seed_participants {
                batch_stmts.push(
                    db.prepare(
                        "INSERT OR IGNORE INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi)
                         VALUES (?1, ?2, 'none', 1, ?3)",
                    )
                    .bind(&[
                        new_sess.id.clone().into(),
                        p.member_id.clone().into(),
                        (p.weight_centi.max(1) as i32).into(),
                    ])?,
                );
            }

            if !batch_stmts.is_empty() {
                db.batch(batch_stmts).await?;
            }
        }
    }

    Ok(created_total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso8601_utc_roundtrip() {
        let secs = parse_iso8601_utc_to_unix("2026-12-15T04:00:00Z");
        assert_eq!(secs, 1_797_307_200);
        assert_eq!(format_iso8601_utc(secs), "2026-12-15T04:00:00Z");
    }
}
