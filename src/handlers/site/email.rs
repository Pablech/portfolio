//! Contact-form handler: sends visitor messages through SMTP.
//!
//! Route: `POST /api/send-email`. This handler is the one deliberate
//! exception to the `ApiError` error-envelope rule: every failure mode
//! returns HTTP `200` with a styled `output` string (HTML `<span>` with
//! colour markup) because the simulated terminal renders `output`
//! verbatim and error styling *is* the user interface. Deliverability
//! feedback beats HTTP semantics here.
//!
//! Security posture:
//!
//! - Message goes from the site's own address **to itself**, with the
//!   visitor's address only as `Reply-To` when it parses as a valid
//!   `Address` — so a malformed/forged sender can never corrupt the
//!   envelope, only degrade the reply convenience.
//! - Subject is prefixed `[Portfolio CLI]` to keep mailbox filtering
//!   trivial.
//! - SMTP I/O runs on `spawn_blocking` because `lettre`'s sync transport
//!   would otherwise stall the async runtime during the handshake.

use axum::{Json, extract::State};
use std::sync::Arc;
use lettre::{Message, SmtpTransport, Transport, message::Mailbox, Address};
use lettre::transport::smtp::authentication::Credentials;

use crate::handlers::structs::{SenfEmailReq, BasicRes};
use crate::core::env::EnvSetting;

/// Sends a contact message via STARTTLS SMTP.
///
/// Empty/blank sender and subject are replaced by placeholder values
/// (`"Anónimo"`, `"Sem assunto"`) instead of being rejected — the form
/// is intentionally friction-free.
///
/// # Panics
///
/// Panics if `USER_SMTP` cannot be parsed as a mailbox, since it is used
/// for both `From:` and `To:`. This is a misconfiguration surfaced at
/// first request rather than a runtime condition; fix the env var.
///
/// # Errors
///
/// Never returns an HTTP error: all outcomes (message-build failure,
/// relay failure, delivery failure, task-join failure) are reported as
/// styled `output` text within a `200` response.
pub async fn send_email(State(env): State<Arc<EnvSetting>>,
        Json(payload): Json<SenfEmailReq>) -> Json<BasicRes> {

    let user_smtp = env.user_smtp.clone();
    let token_smtp = env.token_smtp.clone();
    let server_smtp = env.server_smtp.clone();

    let visitor_email = if payload.from.trim().is_empty() {
        "Anónimo".to_string()
    } else {
        payload.from.clone()
    };

    let raw_subject = if payload.subject.trim().is_empty() {
        "Sem assunto".to_string()
    } else {
        payload.subject.clone()
    };

    let subject = format!("[Portfolio CLI] {}", raw_subject);

    let body_content = format!(
        "Mensagem recebida via Portfolio CLI\n\
         ----------------------------------\n\
         Remetente: {}\n\
         Assunto: {}\n\n\
         Mensagem:\n{}\n",
        visitor_email, raw_subject, payload.body
    );

    let mut email_builder = Message::builder()
        .from(user_smtp.parse().unwrap())
        .to(user_smtp.parse().unwrap())
        .subject(subject);

    // Visitor address enters only as Reply-To; the envelope stays ours.
    if let Ok(addr) = visitor_email.parse::<Address>() {
        let replay_mailbox = Mailbox::new(None, addr);
        email_builder = email_builder.reply_to(replay_mailbox);
    }

    let email = match email_builder.date_now().message_id(None).body(body_content) {
        Ok(m) => m,
        Err(e) => {
            return Json(BasicRes {
                output: format!("<span style='color: #f7768e;'>[✗] Erro na estrutura da mensagem: {}</span>", e),
            });
        }
    };

    let creds = Credentials::new(user_smtp, token_smtp);

    let mailer = match SmtpTransport::starttls_relay(&server_smtp) {
        Ok(builder) => builder.credentials(creds).build(),
        Err(e) => {
            return Json(BasicRes {
                output: format!("<span style='color: #f7768e;'>[✗] Erro de conexão SMTP: {}</span>", e),
            });
        }
    };

    // Sync lettre transport off the async runtime.
    let result = tokio::task::spawn_blocking(move || mailer.send(&email)).await;

    match result {
        Ok(Ok(_)) => Json(BasicRes {
            output: "<span style='color: #9ece6a;'>[✓] E-mail enviado com sucesso!</span>".to_string(),
        }),
        Ok(Err(e)) => Json(BasicRes {
            output: format!("<span style='color: #f7768e;'>[✗] Erro ao enviar: {}</span>", e),
        }),
        Err(_) => Json(BasicRes {
            output: "<span style='color: #f7768e;'>[✗] Erro interno ao processar a tarefa</span>".to_string(),
        }),
    }
}