pub mod authz;
pub mod cron;
pub mod crypto;
pub mod db;
pub mod email;
pub mod error;
pub mod routes;
pub mod sentry;

use std::sync::Arc;

use axum::{
    routing::{get, patch, post, put},
    Router,
};
use tower_service::Service;
use worker::*;

fn build_router(env: Arc<Env>) -> Router {
    Router::new()
        .route("/api/health", get(routes::health::get_health))
        .route("/api/templates", get(routes::groups::list_templates))
        // Auth & UU PDP (PP-AUTH-01, PP-AUTH-02, PP-AUTH-03)
        .route("/api/auth/google/start", get(routes::auth::google_start))
        .route(
            "/api/auth/google/callback",
            get(routes::auth::google_callback),
        )
        .route(
            "/api/auth/email-otp/request",
            post(routes::auth::email_otp_request),
        )
        .route(
            "/api/auth/email-otp/verify",
            post(routes::auth::email_otp_verify),
        )
        .route("/api/auth/logout", post(routes::auth::logout))
        .route(
            "/api/me",
            get(routes::auth::get_me)
                .patch(routes::auth::patch_me)
                .delete(routes::auth::delete_me),
        )
        // Grup, Anggota/Tamu & Jadwal Rutin (PP-GRP-01..04)
        .route(
            "/api/groups",
            get(routes::groups::list_groups).post(routes::groups::create_group),
        )
        .route(
            "/api/groups/{gid}",
            get(routes::groups::get_group).patch(routes::groups::patch_group),
        )
        .route(
            "/api/groups/{gid}/reset-share-token",
            post(routes::groups::reset_share_token),
        )
        .route(
            "/api/groups/{gid}/members",
            get(routes::members::list_members).post(routes::members::create_member),
        )
        .route(
            "/api/groups/{gid}/members/{mid}",
            patch(routes::members::patch_member).delete(routes::members::delete_member),
        )
        .route(
            "/api/groups/{gid}/schedules",
            get(routes::schedules::list_schedules).post(routes::schedules::create_schedule),
        )
        .route(
            "/api/groups/{gid}/schedules/{sid}",
            patch(routes::schedules::patch_schedule).delete(routes::schedules::delete_schedule),
        )
        // Sesi, Biaya, Peserta, Pratinjau & Terbit/Batal Tagihan (PP-SES-01..05, PP-CALC-02..03)
        .route(
            "/api/groups/{gid}/sessions",
            get(routes::sessions::list_group_sessions).post(routes::sessions::create_session),
        )
        .route(
            "/api/sessions/{sid}",
            get(routes::sessions::get_session).patch(routes::sessions::patch_session),
        )
        .route(
            "/api/sessions/{sid}/reset-rsvp-token",
            post(routes::sessions::reset_rsvp_token),
        )
        .route(
            "/api/sessions/{sid}/costs",
            post(routes::sessions::create_cost_item),
        )
        .route(
            "/api/sessions/{sid}/costs/{cid}",
            patch(routes::sessions::patch_cost_item).delete(routes::sessions::delete_cost_item),
        )
        .route(
            "/api/sessions/{sid}/participants/apply-custom",
            post(routes::sessions::apply_custom_to_billed_participants),
        )
        .route(
            "/api/sessions/{sid}/participants/cleanup-absent-guests",
            post(routes::sessions::cleanup_absent_guests),
        )
        .route(
            "/api/sessions/{sid}/participants/{mid}",
            put(routes::sessions::upsert_participant)
                .delete(routes::sessions::delete_session_participant),
        )
        .route(
            "/api/sessions/{sid}/preview",
            get(routes::sessions::get_session_preview),
        )
        .route(
            "/api/sessions/{sid}/issue",
            post(routes::sessions::issue_session),
        )
        .route(
            "/api/sessions/{sid}/cancel-issue",
            post(routes::sessions::cancel_issue_session),
        )
        .route(
            "/api/sessions/{sid}/revise/preview",
            post(routes::sessions::preview_session_revision),
        )
        .route(
            "/api/sessions/{sid}/revise",
            post(routes::sessions::apply_session_revision),
        )
        // Pembayaran Manual, Penggantian, Buku Kas & Reversal (PP-PAY-01, PP-PAY-03, PP-LDG-01..02)
        .route(
            "/api/bills/{bid}/payments",
            post(routes::payments::record_bill_payment),
        )
        .route(
            "/api/groups/{gid}/reimbursements",
            post(routes::payments::record_reimbursement),
        )
        .route(
            "/api/groups/{gid}/kas-incomes",
            post(routes::payments::record_kas_income),
        )
        .route(
            "/api/groups/{gid}/kas-expenses",
            post(routes::payments::record_kas_expense),
        )
        .route(
            "/api/groups/{gid}/kas-batch",
            post(routes::payments::record_kas_batch),
        )
        .route(
            "/api/groups/{gid}/balances",
            get(routes::ledger::get_group_balances),
        )
        .route(
            "/api/groups/{gid}/ledger",
            get(routes::ledger::list_group_ledger),
        )
        .route(
            "/api/groups/{gid}/ledger/{txn_id}/reverse",
            post(routes::ledger::reverse_ledger_txn),
        )
        // Pengingat H+1 & Metrik Validasi MVP (PP-SHR-02, PP-REL-02)
        .route("/api/dashboard", get(routes::dashboard::get_dashboard))
        .route("/api/activity", get(routes::dashboard::list_activity))
        .route(
            "/api/groups/{gid}/reminders",
            get(routes::insights::list_group_reminders),
        )
        .route(
            "/api/groups/{gid}/metrics",
            get(routes::insights::get_group_metrics),
        )
        // Pengaturan Admin (dibatasi ADMIN_EMAILS)
        .route(
            "/api/admin/settings",
            get(routes::admin::get_admin_settings).patch(routes::admin::patch_admin_settings),
        )
        .route(
            "/api/admin/overview",
            get(routes::admin::get_admin_overview),
        )
        .route(
            "/api/admin/groups/{gid}/plan",
            patch(routes::admin::patch_admin_group_plan),
        )
        .route(
            "/api/admin/users/{uid}/plan",
            patch(routes::admin::patch_admin_user_plan),
        )
        // Publik Tanpa Login & Bebas PII (PP-SES-04, PP-PAY-04, PP-LDG-03)
        .route(
            "/api/public/rsvp/{rsvp_token}",
            get(routes::rsvp::get_public_rsvp).post(routes::rsvp::post_public_rsvp),
        )
        .route(
            "/api/public/bills/{bill_token}",
            get(routes::public::get_public_bill),
        )
        .route(
            "/api/public/share/{share_token}",
            get(routes::public::get_public_share),
        )
        .with_state(env)
}

#[event(fetch)]
async fn fetch(
    req: HttpRequest,
    env: Env,
    _ctx: Context,
) -> Result<http::Response<axum::body::Body>> {
    let mut router = build_router(Arc::new(env));
    Ok(router.call(req).await?)
}

/// Cloudflare Cron Trigger *catch-up* (`"5 */6 * * *"` UTC) untuk generasi sesi rutin (`PP-GRP-04`).
#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    let now_secs = (event.schedule() / 1000.0) as i64;
    match cron::generate_due_recurring_sessions(&env, now_secs).await {
        Ok(created) => {
            console_log!(
                "scheduled cron={} selesai: {} sesi rutin baru dibuat",
                event.cron(),
                created
            );
        }
        Err(err) => {
            let mut tags = std::collections::BTreeMap::new();
            tags.insert("cron".to_string(), event.cron());
            sentry::capture_error(&env, &err.message, "cron/scheduled", tags).await;
            console_error!("scheduled session generation failed: {}", err.message);
        }
    }
}
