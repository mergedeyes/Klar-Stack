import type { AccountMeasure, EvidenceSummary, ReportOutcome, ReportSource, ReviewFlag, StrikeSeverity } from "@/lib/api";

// Labels shared by the admin moderation pages (report queue, evidence).

export const REASON_LABELS: Record<string, string> = {
  spam: "Spam",
  harassment: "Harassment or bullying",
  hate_speech: "Hate speech",
  violence: "Violence or graphic content",
  self_harm: "Self-harm or suicide",
  sexual_content: "Sexual content",
  csam: "Child sexual abuse material",
  impersonation: "Impersonation",
  other: "Something else",
  fraud: "Scam or fraud",
  ncii: "Intimate images without consent",
  terrorism: "Terrorism or serious threats",
  illegal_goods: "Illegal goods (drugs, weapons)",
  extremism: "Extremism or glorifying Nazism/fascism",
  copyright: "Copyright or other rights (rights claim)",
  report_misuse: "Misuse of the reporting channels",
};

// Where a report came from (the admin queue).
export const SOURCE_LABELS: Record<ReportSource, string> = {
  user_report: "Report",
  public_notice: "Public notice",
  own_initiative: "Own initiative",
  authority_order: "Authority order",
};

// What a reporter is told about their report (DSA Art. 16(5)).
export const OUTCOME_LABELS: Record<ReportOutcome, string> = {
  removed: "Reviewed — the content was removed",
  account_measure: "Reviewed — action was taken against the account",
  no_violation: "Reviewed — no violation found",
  obsolete: "Content no longer available — it was deleted before we could review it",
  duplicate: "Closed — you had already reported this",
};

export const TRIGGER_LABELS: Record<NonNullable<EvidenceSummary["deletion_trigger"]>, string> = {
  moderation_removal: "Removed by moderation",
  user_deletion: "Deleted by the user",
  account_deletion: "Account deleted",
};

// Labels for the severity of a violation type (the catalog itself comes
// from GET /admin/violations).
export const SEVERITY_LABELS: Record<StrikeSeverity, string> = {
  none: "No strike",
  minor: "Minor · 5 pts, 90 days",
  moderate: "Moderate · 20 pts, 180 days",
  serious: "Serious · 40 pts, 1 year",
  grave: "Grave · 60 pts, 1 year",
  severe: "Severe · 100 pts, doesn't expire",
};

export const MEASURE_LABELS: Record<AccountMeasure, string> = {
  warning: "Warning",
  suspend_7d: "Suspend 7 days",
  suspend_30d: "Suspend 30 days",
  ban: "Suspend permanently",
};

// Account review signals (GET /admin/review-candidates, the review page).
export const FLAG_LABELS: Record<ReviewFlag, string> = {
  burst: "Burst of activity",
  duplicates: "Same text repeated",
  woke_up: "Active again after 60+ days",
};

// Report reasons that most often mean a hijacked or bot account: the report
// queue suggests reviewing the account for these.
export const ACCOUNT_REVIEW_REASONS = new Set(["spam", "fraud", "impersonation"]);
