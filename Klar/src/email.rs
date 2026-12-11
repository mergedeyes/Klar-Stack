//! Email service: every email Klar sends -- account emails (verification,
//! password reset, account locked), moderation and notice outcomes, rights
//! claims, legal updates and admin alerts.
//!
//! The provider is EMAIL_PROVIDER:
//! - `local`: MailHog on localhost:1025, view emails at http://localhost:8025.
//! - `scaleway` (production): Scaleway TEM's HTTPS API. Bunny Magic
//!   Containers blocks outbound SMTP ports (25/465/587/2525), so SMTP relays
//!   time out from inside the container, while HTTPS (443) is open. Scaleway
//!   TEM is the EU-data-residency option: sending and account/log data stay
//!   in the EU.
//! - `ionos` (SMTP relay) and `resend` (HTTPS API): earlier providers, still
//!   selectable, not used in production.

use lettre::{
    message::{header::ContentType, MultiPart, SinglePart}, // building a multipart (text + HTML) email body
    transport::smtp::authentication::Credentials, // username/password pair for SMTP auth
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, // async SMTP client, its send trait, the email type, and the tokio executor it runs on
};
use crate::i18n::Lang;
use resend_rs::{types::CreateEmailBaseOptions, Resend}; // client for the Resend HTTPS email API

// The service is provider-agnostic from the caller's point of view: callers
// just call send_verification/send_password_reset, and this struct decides
// which underlying transport actually delivers the email.
#[derive(Clone)]
pub struct EmailService {
    transport: Transport,   // which provider/connection to send through (see Transport below)
    from_address: String,   // the "From" address used on every outgoing email
    base_url: String,       // public base URL, used to build verification/reset links
    // Where replies go: the From address (noreply@) has no inbox, so a user
    // answering a moderation notice or a lock email would otherwise be
    // talking to nobody. None: no Reply-To header.
    reply_to: Option<String>,
}

// One variant per supported way of actually delivering an email.
#[derive(Clone)]
enum Transport {
    Smtp(AsyncSmtpTransport<Tokio1Executor>), // used for both local MailHog and IONOS SMTP relay
    Resend(Resend),                            // Resend's own HTTPS API client
    ScalewayTem {
        // Scaleway has no Rust SDK, so this transport calls their REST API manually (see send() below)
        client: reqwest::Client,
        secret_key: String,
        project_id: String,
        region: String,
    },
}

// Simple string-wrapping error type; all provider-specific errors get
// normalized into this one type so callers only have to handle one error shape.
#[derive(Debug)]
pub struct EmailError(pub String);

impl std::fmt::Display for EmailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Email error: {}", self.0)
    }
}

/// Which email provider to use, selected via config/env at startup.
#[derive(Debug)]
pub enum EmailProvider {
    Local,       // MailHog, for local development
    Ionos,       // SMTP relay, currently unusable in prod (see module doc comment above)
    Resend,
    ScalewayTem,
}

// Lets EmailProvider be parsed from a plain string (e.g. an env var value),
// case-insensitively, with a couple of accepted aliases for Scaleway TEM.
impl std::str::FromStr for EmailProvider {
    type Err = String;
        fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "ionos" => Ok(Self::Ionos),
            "resend" => Ok(Self::Resend),
            "scaleway" | "tem" | "scaleway_tem" => Ok(Self::ScalewayTem),
            _ => Err(format!("Unknown email provider: {}", s)),
        }
    }
}

/// Escapes text for the HTML body. Usernames are already limited to
/// letters, digits and underscores, but the template shouldn't depend on it.
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The footer line of most emails. Mails that must not look like something
/// the user could opt out of bring their own (see `send_legal_update`).
const DEFAULT_FOOTER: &str = "Diese E-Mail wurde automatisch von Klar versendet.";
const DEFAULT_FOOTER_EN: &str = "This email was sent automatically by Klar.";

/// Wraps email content in the shared HTML template (adapted from the
/// well-known htmlemail.io transactional template). Keeps a single place
/// for the CSS/layout so all emails stay visually consistent.
// Every style is inline: the Gmail app ignores <style> blocks for non-Google
// accounts (IMAP, GMX, …), which left those users with an unstyled mail that
// looked like plain text. The <style> block only carries the mobile media
// query as a progressive enhancement for clients that do support it.
fn render_html_email(preheader: &str, intro: &str, button_label: &str, button_url: &str, note: &str) -> String {
    render_html_email_with_footer(preheader, intro, button_label, button_url, note, DEFAULT_FOOTER)
}

/// render_html_email for the emails that follow the account's language.
fn render_html_email_in(lang: Lang, preheader: &str, intro: &str, button_label: &str, button_url: &str, note: &str) -> String {
    let footer = match lang {
        Lang::En => DEFAULT_FOOTER_EN,
        Lang::De => DEFAULT_FOOTER,
    };
    render_html_email_full(lang, preheader, intro, button_label, button_url, note, footer)
}

fn render_html_email_with_footer(
    preheader: &str,
    intro: &str,
    button_label: &str,
    button_url: &str,
    note: &str,
    footer: &str,
) -> String {
    render_html_email_full(Lang::De, preheader, intro, button_label, button_url, note, footer)
}

fn render_html_email_full(
    lang: Lang,
    preheader: &str,
    intro: &str,
    button_label: &str,
    button_url: &str,
    note: &str,
    footer: &str,
) -> String {
    const FONT: &str = "font-family: Helvetica, Arial, sans-serif;";
    format!(
        r##"<!doctype html>
<html lang="{html_lang}">
  <head>
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <meta http-equiv="Content-Type" content="text/html; charset=UTF-8">
    <title>Klar</title>
    <style type="text/css">
    @media only screen and (max-width: 640px) {{
      .wrapper {{ padding: 16px !important; }}
      .container {{ padding-top: 8px !important; }}
      .main {{ border-left-width: 0 !important; border-radius: 0 !important; border-right-width: 0 !important; }}
      .btn-table, .btn-link {{ width: 100% !important; }}
    }}
    </style>
  </head>
  <body style="{font} font-size: 16px; line-height: 1.4; background-color: #f4f5f6; margin: 0; padding: 0; -webkit-text-size-adjust: 100%; -ms-text-size-adjust: 100%;">
    <span style="color: transparent; display: none; height: 0; max-height: 0; max-width: 0; opacity: 0; overflow: hidden; mso-hide: all; visibility: hidden; width: 0;">{preheader}</span>
    <table role="presentation" border="0" cellpadding="0" cellspacing="0" width="100%" style="border-collapse: collapse; width: 100%; background-color: #f4f5f6;">
      <tr>
        <td align="center" class="container" style="{font} padding: 24px 0 0 0; vertical-align: top;">
          <table role="presentation" border="0" cellpadding="0" cellspacing="0" width="100%" class="main" style="border-collapse: separate; width: 100%; max-width: 600px; background-color: #ffffff; border: 1px solid #eaebed; border-radius: 16px;">
            <tr>
              <td class="wrapper" style="{font} font-size: 16px; line-height: 1.4; color: #1f2328; padding: 24px; vertical-align: top;">
                <p style="{font} font-size: 16px; font-weight: normal; margin: 0 0 16px 0;">{intro}</p>
                <table role="presentation" border="0" cellpadding="0" cellspacing="0" class="btn-table" style="border-collapse: separate; margin: 0 0 16px 0;">
                  <tr>
                    <td align="center" bgcolor="#0867ec" style="background-color: #0867ec; border-radius: 4px;">
                      <a href="{button_url}" target="_blank" class="btn-link" style="{font} background-color: #0867ec; border: solid 2px #0867ec; border-radius: 4px; box-sizing: border-box; color: #ffffff; display: inline-block; font-size: 16px; font-weight: bold; margin: 0; padding: 12px 24px; text-align: center; text-decoration: none;">{button_label}</a>
                    </td>
                  </tr>
                </table>
                <p style="{font} font-size: 16px; font-weight: normal; margin: 0;">{note}</p>
              </td>
            </tr>
          </table>
          <table role="presentation" border="0" cellpadding="0" cellspacing="0" width="100%" style="border-collapse: collapse; width: 100%; max-width: 600px;">
            <tr>
              <td align="center" style="{font} color: #9a9ea6; font-size: 14px; line-height: 1.4; padding: 24px 16px; text-align: center;">
                {footer}
              </td>
            </tr>
          </table>
        </td>
      </tr>
    </table>
  </body>
</html>"##,
        font = FONT,
        html_lang = match lang {
            Lang::En => "en",
            Lang::De => "de",
        },
        preheader = preheader,
        intro = intro,
        button_url = button_url,
        button_label = button_label,
        note = note,
        footer = footer,
    )
}

impl EmailService {
    pub fn new(
        provider: EmailProvider,
        smtp_host: &str,
        smtp_port: u16,
        smtp_from: &str,
        // Reused across providers rather than adding new fn params:
        // - Ionos: SMTP password
        // - Resend: API key
        // - ScalewayTem: "SECRET_KEY|PROJECT_ID" (Scaleway needs both a
        //   secret key and a project ID to send, packed into this one
        //   slot since EmailService::new()'s signature is otherwise shared
        //   across every provider). smtp_host doubles as the region
        //   (e.g. "fr-par"), defaulting to "fr-par" if left empty.
        smtp_pass: Option<&str>,
        base_url: &str,
    ) -> Self {
        // Build the right Transport variant for the configured provider. Each arm
        // sets up whatever that provider actually needs to authenticate and send.
        let transport = match provider {
            EmailProvider::Local => {
                // builder_dangerous skips TLS certificate validation, fine for a local
                // MailHog instance but not something to use against a real mail server.
                Transport::Smtp(
                    AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(smtp_host)
                        .port(smtp_port)
                        .build()
                )
            }

            EmailProvider::Ionos => {
                let pass = smtp_pass.expect("SMTP_PASS required");

                // starttls_relay sets up a proper encrypted SMTP connection with
                // certificate validation, plus username/password auth.
                Transport::Smtp(
                    AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(smtp_host)
                        .expect("Invalid SMTP host")
                        .port(smtp_port)
                        .credentials(Credentials::new(
                            smtp_from.to_string(),
                            pass.to_string(),
                        ))
                        .build()
                )
            }

            EmailProvider::Resend => {
                // Resend just needs an API key, no host/port involved.
                let api_key = smtp_pass.expect("SMTP_PASS (Resend API key) required");
                Transport::Resend(Resend::new(api_key))
            }

            EmailProvider::ScalewayTem => {
                // Unpack the "SECRET_KEY|PROJECT_ID" value described in the doc comment above.
                let packed = smtp_pass.expect("SMTP_PASS (\"SECRET_KEY|PROJECT_ID\") required for Scaleway TEM");
                let (secret_key, project_id) = packed
                    .split_once('|')
                    .expect("SMTP_PASS for Scaleway TEM must be \"SECRET_KEY|PROJECT_ID\"");

                // smtp_host is repurposed to carry the Scaleway region here, falling back
                // to Paris if not set.
                let region = if smtp_host.is_empty() { "fr-par" } else { smtp_host };

                Transport::ScalewayTem {
                    client: reqwest::Client::new(),
                    secret_key: secret_key.to_string(),
                    project_id: project_id.to_string(),
                    region: region.to_string(),
                }
            }
        };

        Self {
            transport,
            from_address: smtp_from.to_string(),
            base_url: base_url.to_string(),
            reply_to: None,
        }
    }

    /// Sets the Reply-To address for every email except the verification
    /// email (see `send_verification`). Empty: none.
    pub fn with_reply_to(mut self, address: &str) -> Self {
        let address = address.trim();
        self.reply_to = (!address.is_empty()).then(|| address.to_string());
        self
    }

    /// Send email verification link, in the account's language.
    pub async fn send_verification(&self, lang: Lang, to_email: &str, username: &str, token: &str) -> Result<(), EmailError> {
        // Build the link the user clicks to verify their address.
        let verify_url = format!("{}/verify-email?token={}", self.base_url, token);
        let name = escape_html(username);

        // Plain-text fallback body (for mail clients that don't render
        // HTML), then the HTML body's parts.
        let (subject, text, preheader, intro, button, note) = match lang {
            Lang::En => (
                "Confirm your email for Klar",
                format!(
                    "Hi {username},\n\n\
                     welcome to Klar! Please confirm your email address:\n\n\
                     {verify_url}\n\n\
                     The link is valid for 24 hours.\n\n\
                     If you didn't sign up for Klar, ignore this email."
                ),
                "Confirm your email address for Klar",
                format!("Hi {name},<br><br>welcome to Klar! Please confirm your email address to get started."),
                "Confirm email",
                "The link is valid for 24 hours. If you didn't sign up for Klar, ignore this email.",
            ),
            Lang::De => (
                "Bestätige deine E-Mail bei Klar",
                format!(
                    "Hallo {username},\n\n\
                     willkommen bei Klar! Bitte bestätige deine E-Mail-Adresse:\n\n\
                     {verify_url}\n\n\
                     Der Link ist 24 Stunden gültig.\n\n\
                     Wenn du dich nicht bei Klar registriert hast, ignoriere diese E-Mail."
                ),
                "Bestätige deine E-Mail-Adresse bei Klar",
                format!("Hallo {name},<br><br>willkommen bei Klar! Bitte bestätige deine E-Mail-Adresse, um loszulegen."),
                "E-Mail bestätigen",
                "Der Link ist 24 Stunden gültig. Wenn du dich nicht bei Klar registriert hast, ignoriere diese E-Mail.",
            ),
        };
        let html = render_html_email_in(lang, preheader, &intro, button, &verify_url, note);

        // No Reply-To: replies to a verification email only ever mean
        // "here's my code" or bounce noise, and noreply@ has no inbox.
        self.send_with(to_email, subject, &text, &html, None).await
    }

    /// Tell a user that a moderation decision affects their content (DSA
    /// Art. 17). The statement itself is only on the linked page, so the
    /// email reveals nothing beyond "there is a decision" if it's read by
    /// someone else.
    pub async fn send_moderation_notice(&self, to_email: &str, decision_id: uuid::Uuid) -> Result<(), EmailError> {
        let url = format!("{}/moderation/decisions/{}", self.base_url, decision_id);

        let text = format!(
            "Moderationsentscheidung zu deinem Inhalt\n\n\
             Wir haben eine Entscheidung zu einem deiner Inhalte bei Klar getroffen. \
             Die Begruendung und wie du widersprechen kannst, findest du hier:\n\n\
             {}\n\n\
             Du musst dafuer angemeldet sein.",
            url
        );

        let html = render_html_email(
            "Eine Moderationsentscheidung zu deinem Inhalt bei Klar",
            "Wir haben eine Entscheidung zu einem deiner Inhalte bei Klar getroffen. Die Begruendung und wie du widersprechen kannst, findest du unter dem folgenden Link.",
            "Begruendung ansehen",
            &url,
            "Du musst dafuer bei Klar angemeldet sein.",
        );

        self.send(to_email, "Moderationsentscheidung zu deinem Inhalt bei Klar", &text, &html).await
    }

    /// An alert for an admin (alerts.rs): what is waiting, with a link to the
    /// admin page. Counts and kinds only, never content or names.
    pub async fn send_admin_alert(&self, to_email: &str, subject: &str, message: &str, path: &str) -> Result<(), EmailError> {
        let url = format!("{}{}", self.base_url, path);
        let text = format!("{}\n\n{}\n\n{}", subject, message, url);
        let html = render_html_email(
            subject,
            &escape_html(message).replace('\n', "<br>"),
            "Öffnen",
            &url,
            "Du bekommst diese E-Mail, weil deine Adresse als Admin von Klar eingetragen ist.",
        );
        self.send(to_email, subject, &text, &html).await
    }

    /// Confirms receipt of a notice about illegal content (DSA Art. 16(4))
    /// with the private status link. Like the rights-claim confirmation, the
    /// token is in the URL fragment, which never reaches a server log.
    pub async fn send_notice_received(&self, to_email: &str, notice_id: uuid::Uuid, token: &str) -> Result<(), EmailError> {
        let url = format!("{}/notices/status/{}#{}", self.base_url, notice_id, token);
        let text = format!(
            "Deine Meldung ist bei Klar eingegangen\n\n\
             Wir pruefen den gemeldeten Inhalt und informieren dich per E-Mail ueber unsere Entscheidung. \
             Den Stand kannst du jederzeit hier ansehen:\n\n{}\n\n\
             Bewahre diesen Link auf und gib ihn nicht weiter -- er ist dein Zugang zu dieser Meldung.",
            url
        );
        let html = render_html_email(
            "Deine Meldung ist bei Klar eingegangen",
            "Wir prüfen den gemeldeten Inhalt und informieren dich per E-Mail über unsere Entscheidung. Den Stand kannst du jederzeit über den folgenden Link ansehen.",
            "Stand ansehen",
            &url,
            "Bewahre diesen Link auf und gib ihn nicht weiter – er ist dein Zugang zu dieser Meldung.",
        );
        self.send(to_email, "Deine Meldung ist bei Klar eingegangen", &text, &html).await
    }

    /// Tells someone who used the public notice form what came of it (DSA
    /// Art. 16(5)), without naming the person concerned.
    pub async fn send_notice_outcome(&self, to_email: &str, notice_id: uuid::Uuid, outcome: &str) -> Result<(), EmailError> {
        let url = format!("{}/notices/status/{}", self.base_url, notice_id);
        let message = match outcome {
            "removed" => "Wir haben den gemeldeten Inhalt geprüft und entfernt.",
            "account_measure" => "Wir haben den gemeldeten Inhalt geprüft und Maßnahmen gegen das Konto ergriffen.",
            "obsolete" => "Der gemeldete Inhalt wurde gelöscht, bevor wir ihn prüfen konnten. Er ist nicht mehr verfügbar.",
            _ => "Wir haben den gemeldeten Inhalt geprüft und keinen Verstoß gegen das Gesetz oder unsere Nutzungsbedingungen festgestellt. Er bleibt deshalb sichtbar.",
        };
        let note = "Bist du mit der Entscheidung nicht einverstanden, schreib uns an kontakt@klarsocial.eu. Dir stehen \
                    außerdem eine außergerichtliche Streitbeilegung (Art. 21 DSA) und der Rechtsweg offen.";
        let text = format!("Entscheidung zu deiner Meldung bei Klar\n\n{}\n\n{}\n\n{}", message, note, url);
        let html = render_html_email(
            "Entscheidung zu deiner Meldung bei Klar",
            message,
            "Meldung ansehen",
            &url,
            note,
        );
        self.send(to_email, "Entscheidung zu deiner Meldung bei Klar", &text, &html).await
    }

    /// The statement of a measure against someone who used the public forms
    /// without an account (report_misuse.rs): they have no statement page,
    /// so the email is the statement, and their objection comes back to
    /// kontakt@ (EMAIL_REPLY_TO).
    pub async fn send_report_misuse_notice(
        &self,
        to_email: &str,
        measure: crate::report_misuse::Measure,
        statement: &str,
    ) -> Result<(), EmailError> {
        let subject = match measure {
            crate::report_misuse::Measure::Warning => "Verwarnung wegen unbegründeter Meldungen bei Klar",
            crate::report_misuse::Measure::Suspension => "Deine Meldungen bei Klar werden vorübergehend nicht bearbeitet",
        };
        let url = format!("{}/nutzungsbedingungen", self.base_url);
        let note = format!(
            "Rechtsgrundlage: {}. Bist du mit dieser Entscheidung nicht einverstanden, antworte innerhalb von sechs \
             Monaten auf diese E-Mail oder schreib an kontakt@klarsocial.eu; ein Mitglied unseres Teams prüft deinen \
             Widerspruch. Dir stehen außerdem eine außergerichtliche Streitbeilegung (Art. 21 DSA) und der Rechtsweg offen.",
            crate::report_misuse::GROUND
        );
        let text = format!("{}\n\n{}\n\n{}\n\n{}", subject, statement, note, url);
        // The statement holds the admin's own words: escaped, with its
        // paragraphs kept.
        let body = escape_html(statement).replace("\n\n", "<br><br>");
        let html = render_html_email(subject, &body, "Nutzungsbedingungen ansehen", &url, &escape_html(&note));
        self.send(to_email, subject, &text, &html).await
    }

    /// A week before an account that never verified its email address is
    /// deleted: a fresh verification link, and the date.
    pub async fn send_verification_reminder(
        &self,
        lang: Lang,
        to_email: &str,
        username: &str,
        token: &str,
        deletion_on: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), EmailError> {
        let verify_url = format!("{}/verify-email?token={}", self.base_url, token);
        let name = escape_html(username);
        let (subject, text, preheader, intro, button, note) = match lang {
            Lang::En => {
                let on = deletion_on.format("%-d %B %Y");
                (
                    "Your Klar account will be deleted unless you confirm your email",
                    format!(
                        "Hi {username},\n\n\
                         your email address on Klar isn't confirmed yet. We delete accounts without a confirmed \
                         address after 30 days; yours on {on}. Confirm it here and it stays:\n\n{verify_url}\n\n\
                         If you didn't sign up for Klar, ignore this email."
                    ),
                    "Confirm your email address for Klar",
                    format!(
                        "Hi {name},<br><br>your email address on Klar isn't confirmed yet. We delete accounts without a confirmed address after 30 days; yours on {on}. Confirm it and it stays."
                    ),
                    "Confirm email",
                    "The link is valid for 7 days. If you didn't sign up for Klar, ignore this email.",
                )
            }
            Lang::De => {
                let on = deletion_on.format("%d.%m.%Y");
                (
                    "Dein Klar-Konto wird ohne Bestätigung gelöscht",
                    format!(
                        "Hallo {username},\n\n\
                         deine E-Mail-Adresse bei Klar ist noch nicht bestätigt. Konten ohne bestätigte Adresse löschen wir \
                         nach 30 Tagen; deines am {on}. Bestätige sie hier, dann bleibt es bestehen:\n\n{verify_url}\n\n\
                         Wenn du dich nicht bei Klar registriert hast, ignoriere diese E-Mail."
                    ),
                    "Bestätige deine E-Mail-Adresse bei Klar",
                    format!(
                        "Hallo {name},<br><br>deine E-Mail-Adresse bei Klar ist noch nicht bestätigt. Konten ohne bestätigte Adresse löschen wir nach 30 Tagen; deines am {on}. Bestätige sie, dann bleibt es bestehen."
                    ),
                    "E-Mail bestätigen",
                    "Der Link ist 7 Tage gültig. Wenn du dich nicht bei Klar registriert hast, ignoriere diese E-Mail.",
                )
            }
        };
        let html = render_html_email_in(lang, preheader, &intro, button, &verify_url, note);
        // Like the verification email: no Reply-To.
        self.send_with(to_email, subject, &text, &html, None).await
    }

    /// Two weeks before a permanently suspended account is deleted: when,
    /// and that the data can still be exported or the decision objected to.
    pub async fn send_ban_deletion_notice(
        &self,
        to_email: &str,
        decision_id: uuid::Uuid,
        deletion_on: &str,
    ) -> Result<(), EmailError> {
        let url = format!("{}/moderation/decisions/{}", self.base_url, decision_id);

        let text = format!(
            "Dein Klar-Konto wird am {} geloescht\n\n\
             Dein Konto ist dauerhaft gesperrt. Nach Ablauf der Widerspruchsfrist loeschen wir es am {} \
             mit allen Inhalten. Bis dahin kannst du in den Einstellungen deine Daten exportieren oder \
             der Entscheidung widersprechen:\n\n\
             {}\n\n\
             Du musst dafuer angemeldet sein.",
            deletion_on, deletion_on, url
        );

        let html = render_html_email(
            &format!("Dein Klar-Konto wird am {} gelöscht", deletion_on),
            &format!(
                "Dein Konto ist dauerhaft gesperrt. Nach Ablauf der Widerspruchsfrist löschen wir es am {} mit allen Inhalten. Bis dahin kannst du in den Einstellungen deine Daten exportieren oder der Entscheidung widersprechen.",
                deletion_on
            ),
            "Entscheidung ansehen",
            &url,
            "Du musst dafuer bei Klar angemeldet sein.",
        );

        self.send(to_email, "Dein Klar-Konto wird bald geloescht", &text, &html).await
    }

    /// Confirm receipt of a rights claim (DSA Art. 16(4)) with the private
    /// status link. The token is in the URL fragment, which browsers never
    /// send to a server, so it can't end up in any access log.
    pub async fn send_rights_claim_received(&self, to_email: &str, claim_id: uuid::Uuid, token: &str) -> Result<(), EmailError> {
        let url = format!("{}/rights/status/{}#{}", self.base_url, claim_id, token);

        let text = format!(
            "Deine Rechte-Meldung ist bei Klar eingegangen\n\n\
             Wir pruefen deine Meldung und informieren dich per E-Mail ueber das Ergebnis. \
             Den Stand kannst du jederzeit hier ansehen:\n\n\
             {}\n\n\
             Bewahre diesen Link auf und gib ihn nicht weiter -- er ist dein Zugang zu dieser Meldung.",
            url
        );
        let html = render_html_email(
            "Deine Rechte-Meldung ist bei Klar eingegangen",
            "Wir pruefen deine Meldung und informieren dich per E-Mail ueber das Ergebnis. Den Stand kannst du jederzeit ueber den folgenden Link ansehen.",
            "Stand ansehen",
            &url,
            "Bewahre diesen Link auf und gib ihn nicht weiter -- er ist dein Zugang zu dieser Meldung.",
        );
        self.send(to_email, "Deine Rechte-Meldung ist bei Klar eingegangen", &text, &html).await
    }

    /// A step in a rights claim (evidence request, decision, restoration),
    /// with the message itself in the email. The button leads to the status
    /// page, which needs the link from the confirmation email.
    pub async fn send_rights_claim_update(
        &self,
        to_email: &str,
        claim_id: uuid::Uuid,
        subject: &str,
        message: &str,
    ) -> Result<(), EmailError> {
        let url = format!("{}/rights/status/{}", self.base_url, claim_id);
        let text = format!(
            "{}\n\n{}\n\n\
             Antworten oder den Stand ansehen kannst du ueber den Link aus deiner Bestaetigungs-E-Mail.",
            subject, message
        );
        let escaped = message.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let html = render_html_email(
            subject,
            &escaped,
            "Zur Meldung",
            &url,
            "Antworten oder den Stand ansehen kannst du ueber den Link aus deiner Bestaetigungs-E-Mail.",
        );
        self.send(to_email, subject, &text, &html).await
    }

    /// Tell the owner of an account we locked because we suspect someone
    /// else is using it: why, what happened (all devices signed out), and
    /// the reset link that unlocks it. Replies go to the contact address,
    /// for owners who can't use the link (e.g. their inbox was taken over
    /// too).
    pub async fn send_account_locked(&self, lang: Lang, to_email: &str, username: &str, token: &str) -> Result<(), EmailError> {
        let reset_url = format!("{}/reset-password?token={}", self.base_url, token);
        let contact = self.reply_to.as_deref().unwrap_or("kontakt@klarsocial.eu");
        let name = escape_html(username);

        let (subject, text, preheader, intro, button, note) = match lang {
            Lang::En => (
                "Your Klar account has been locked as a precaution",
                format!(
                    "Hi {username},\n\n\
                     we've locked your Klar account as a precaution.\n\n\
                     There was activity on your account that suggests someone else is using it, so we signed you \
                     out on all devices and locked the account.\n\n\
                     A new password unlocks it:\n\n\
                     {reset_url}\n\n\
                     The link is valid for 24 hours; after that you can ask for a new one when you sign in. \
                     Choose a password you don't use anywhere else.\n\n\
                     If you're stuck or have questions, reply to this email or write to {contact}."
                ),
                "We've locked your Klar account as a precaution",
                format!(
                    "Hi {name},<br><br>there was activity on your account that suggests someone else is using it, so we signed you out on all devices and locked the account. A new password unlocks it."
                ),
                "Set a new password",
                format!(
                    "The link is valid for 24 hours; after that you can ask for a new one when you sign in. Choose a password you don't use anywhere else. If you're stuck, reply to this email or write to {contact}."
                ),
            ),
            Lang::De => (
                "Dein Klar-Konto wurde vorsorglich gesperrt",
                format!(
                    "Hallo {username},\n\n\
                     wir haben dein Klar-Konto vorsorglich gesperrt.\n\n\
                     Auf deinem Konto gab es Aktivität, die darauf hindeutet, dass jemand anderes es benutzt. \
                     Wir haben dich deshalb auf allen Geräten abgemeldet und das Konto gesperrt.\n\n\
                     Mit einem neuen Passwort entsperrst du es wieder:\n\n\
                     {reset_url}\n\n\
                     Der Link ist 24 Stunden gültig; danach kannst du beim Anmelden einen neuen anfordern. \
                     Nimm ein Passwort, das du nirgends sonst verwendest.\n\n\
                     Kommst du nicht weiter oder hast du Fragen, antworte auf diese E-Mail oder schreib an {contact}."
                ),
                "Wir haben dein Klar-Konto vorsorglich gesperrt",
                format!(
                    "Hallo {name},<br><br>auf deinem Konto gab es Aktivität, die darauf hindeutet, dass jemand anderes es benutzt. Wir haben dich deshalb auf allen Geräten abgemeldet und das Konto gesperrt. Mit einem neuen Passwort entsperrst du es wieder."
                ),
                "Neues Passwort festlegen",
                format!(
                    "Der Link ist 24 Stunden gültig; danach kannst du beim Anmelden einen neuen anfordern. Nimm ein Passwort, das du nirgends sonst verwendest. Kommst du nicht weiter, antworte auf diese E-Mail oder schreib an {contact}."
                ),
            ),
        };
        let html = render_html_email_in(lang, preheader, &intro, button, &reset_url, &note);

        self.send(to_email, subject, &text, &html).await
    }

    /// Tell a user that the Terms of Service and/or the privacy policy
    /// changed: what changed (the admin's summary) and where to read it.
    /// For Terms changes, that they're asked to accept on their next visit.
    pub async fn send_legal_update(
        &self,
        to_email: &str,
        username: &str,
        documents: &[String],
        summary: &str,
        requires_acceptance: bool,
    ) -> Result<(), EmailError> {
        let terms = documents.iter().any(|d| d == "terms");
        let privacy = documents.iter().any(|d| d == "privacy");
        let what = match (terms, privacy) {
            (true, true) => "unsere Nutzungsbedingungen und unsere Datenschutzerklärung",
            (true, false) => "unsere Nutzungsbedingungen",
            _ => "unsere Datenschutzerklärung",
        };
        let url = if terms {
            format!("{}/nutzungsbedingungen", self.base_url)
        } else {
            format!("{}/datenschutz", self.base_url)
        };
        let next = if requires_acceptance {
            "Beim nächsten Öffnen von Klar bitten wir dich, den neuen Nutzungsbedingungen zuzustimmen. Bist du \
             nicht einverstanden, kannst du dein Konto in den Einstellungen löschen und vorher deine Daten \
             exportieren."
        } else {
            "Du musst nichts tun."
        };

        // These notices are a legal duty (DSA Art. 14(2), GDPR transparency),
        // not marketing, so they have no unsubscribe link. The footer says so,
        // so that users don't report the mail as spam for lacking one.
        let footer = "Du erhältst diese E-Mail, weil du ein Klar-Konto hast. Über Änderungen unserer \
                      Nutzungsbedingungen und Datenschutzerklärung müssen wir dich informieren, deshalb \
                      kannst du diese E-Mails nicht abbestellen.";

        let text = format!(
            "Rechtlicher Hinweis\n\nHallo {},\n\nwir haben {} geändert.\n\nWas sich ändert:\n{}\n\n{}\n\nDie vollständige Fassung: {}\n\n--\n{}",
            username, what, summary, next, url, footer
        );
        // Escaped, and its line breaks (the notice files are written as short
        // paragraphs and lists) kept.
        let escaped = escape_html(summary).replace('\n', "<br>");
        let headline = format!("Wir haben {} geändert", what);
        let html = render_html_email_with_footer(
            &headline,
            // The preheader is hidden, so the headline is repeated in the body.
            &format!(
                "<span style=\"font-size: 12px; font-weight: bold; letter-spacing: 0.08em; text-transform: uppercase; color: #59636e;\">Rechtlicher Hinweis</span><br><br>Hallo {},<br><br><strong>wir haben {} geändert.</strong><br><br>Was sich ändert:<br>{}",
                escape_html(username),
                what,
                escaped
            ),
            "Vollständige Fassung lesen",
            &url,
            next,
            footer,
        );

        // Says which document it is, so it reads as a legal notice and not
        // as news about Klar.
        let subject = match (terms, privacy) {
            (true, true) => "Rechtlicher Hinweis: geänderte Nutzungsbedingungen und Datenschutzerklärung",
            (true, false) => "Rechtlicher Hinweis: geänderte Nutzungsbedingungen",
            _ => "Rechtlicher Hinweis: geänderte Datenschutzerklärung",
        };
        self.send(to_email, subject, &text, &html).await
    }

    /// Send password reset link, in the account's language.
    pub async fn send_password_reset(&self, lang: Lang, to_email: &str, token: &str) -> Result<(), EmailError> {
        // Build the link the user clicks to reset their password.
        let reset_url = format!("{}/reset-password?token={}", self.base_url, token);

        let (subject, text, preheader, intro, button, note) = match lang {
            Lang::En => (
                "Reset your Klar password",
                format!(
                    "Reset your password\n\n\
                     Click the link below to reset your password:\n\n\
                     {reset_url}\n\n\
                     The link is valid for 1 hour.\n\n\
                     If you didn't ask for this, ignore this email."
                ),
                "Reset your password for Klar",
                "You asked to reset your password for Klar.",
                "Reset password",
                "The link is valid for 1 hour. If you didn't ask for this, ignore this email.",
            ),
            Lang::De => (
                "Passwort zurücksetzen bei Klar",
                format!(
                    "Passwort zurücksetzen\n\n\
                     Klicke auf den folgenden Link, um dein Passwort zurückzusetzen:\n\n\
                     {reset_url}\n\n\
                     Der Link ist 1 Stunde gültig.\n\n\
                     Wenn du diese Anfrage nicht gestellt hast, ignoriere diese E-Mail."
                ),
                "Setze dein Passwort bei Klar zurück",
                "Du hast angefragt, dein Passwort bei Klar zurückzusetzen.",
                "Passwort zurücksetzen",
                "Der Link ist 1 Stunde gültig. Wenn du diese Anfrage nicht gestellt hast, ignoriere diese E-Mail.",
            ),
        };
        let html = render_html_email_in(lang, preheader, intro, button, &reset_url, note);

        self.send(to_email, subject, &text, &html).await
    }

    /// Send an email with both plain-text and HTML alternatives, with the
    /// configured Reply-To.
    async fn send(&self, to: &str, subject: &str, text: &str, html: &str) -> Result<(), EmailError> {
        self.send_with(to, subject, text, html, self.reply_to.as_deref()).await
    }

    async fn send_with(&self, to: &str, subject: &str, text: &str, html: &str, reply_to: Option<&str>) -> Result<(), EmailError> {
        // Dispatch on the configured transport; each provider builds and sends the
        // message differently, but all three end up either Ok(()) or an EmailError.
        match &self.transport {
            Transport::Smtp(mailer) => {
                // Used for both Local (MailHog) and Ionos: build a standard multipart
                // email (plain text + HTML alternative) and hand it to lettre's SMTP client.
                let mut builder = Message::builder()
                    .from(self.from_address.parse().map_err(|e| EmailError(format!("Invalid from: {}", e)))?)
                    .to(to.parse().map_err(|e| EmailError(format!("Invalid to: {}", e)))?);
                if let Some(reply_to) = reply_to {
                    builder = builder.reply_to(reply_to.parse().map_err(|e| EmailError(format!("Invalid reply-to: {}", e)))?);
                }
                let email = builder
                    .subject(subject)
                    .multipart(
                        MultiPart::alternative()
                            .singlepart(
                                SinglePart::builder()
                                    .header(ContentType::TEXT_PLAIN)
                                    .body(text.to_string()),
                            )
                            .singlepart(
                                SinglePart::builder()
                                    .header(ContentType::TEXT_HTML)
                                    .body(html.to_string()),
                            ),
                    )
                    .map_err(|e| EmailError(format!("Failed to build email: {}", e)))?;

                mailer
                    .send(email)
                    .await
                    .map_err(|e| EmailError(format!("Failed to send email: {}", e)))?;
            }

            Transport::Resend(resend) => {
                // Resend's own client type handles building and sending the request.
                let mut email = CreateEmailBaseOptions::new(
                    self.from_address.as_str(),
                    [to],
                    subject,
                )
                .with_html(html)
                .with_text(text);
                if let Some(reply_to) = reply_to {
                    email = email.with_reply(reply_to);
                }

                resend
                    .emails
                    .send(email)
                    .await
                    .map_err(|e| EmailError(format!("Resend API error: {}", e)))?;
            }

            Transport::ScalewayTem { client, secret_key, project_id, region } => {
                // Scaleway TEM has no official Rust SDK, so this calls its
                // plain REST API directly. Schema per their docs:
                // POST /transactional-email/v1alpha1/regions/{region}/emails
                // Auth via X-Auth-Token header (not Bearer).
                // Note: Scaleway requires subjects to be at least 10
                // characters; both of ours already clear that easily.
                let mut payload = serde_json::json!({
                    "from": { "email": self.from_address },
                    "to": [{ "email": to }],
                    "subject": subject,
                    "text": text,
                    "html": html,
                    "project_id": project_id,
                });
                if let Some(reply_to) = reply_to {
                    payload["additional_headers"] = serde_json::json!([{ "key": "Reply-To", "value": reply_to }]);
                }

                let body_bytes = serde_json::to_vec(&payload)
                    .map_err(|e| EmailError(format!("Failed to serialize request: {}", e)))?;

                let url = format!(
                    "https://api.scaleway.com/transactional-email/v1alpha1/regions/{}/emails",
                    region
                );

                let response = client
                    .post(&url)
                    .header("X-Auth-Token", secret_key)
                    .header("Content-Type", "application/json")
                    .body(body_bytes)
                    .send()
                    .await
                    .map_err(|e| EmailError(format!("Scaleway TEM request failed: {}", e)))?;

                // reqwest doesn't turn non-2xx responses into an Err on its own, so
                // this checks the status explicitly and surfaces the response body
                // (Scaleway's error details) in the returned EmailError.
                if !response.status().is_success() {
                    let status = response.status();
                    let text_body = response.text().await.unwrap_or_default();
                    return Err(EmailError(format!(
                        "Scaleway TEM API error ({}): {}",
                        status, text_body
                    )));
                }
            }
        }

        // DEBUG, not INFO: it's routine, and it would put an email address
        // into the production log for every message sent.
        tracing::debug!("Email sent to {}: {}", to, subject);
        Ok(())
    }
}
