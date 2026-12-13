# Moderation

How Klar handles reports, from the first automatic response to account measures. The numbers
here are the values in the code. How the team works with them day to day is in the
[admin runbook](../admin-runbook.md).

## What can be reported

Signed-in users report a **post**, **comment**, **profile** or **direct message** with one of
these reasons. Anyone can also report illegal content through the public notice form, and
rights holders use the rights-claim form.

| Reason | Key | Automatic first response | Evidence copy | Queue priority |
| --- | --- | --- | --- | --- |
| Child sexual abuse material | `csam` | Hidden at once | yes | critical |
| Intimate images without consent | `ncii` | Hidden at once | yes | critical |
| Violence | `violence` | Behind a warning | yes | high |
| Self-harm | `self_harm` | Behind a warning | yes | high |
| Sexual content | `sexual_content` | Behind a warning | yes | high |
| Terrorism | `terrorism` | Behind a warning | yes | high |
| Hate speech | `hate_speech` | — | yes | normal |
| Harassment | `harassment` | — | yes | normal |
| Extremism | `extremism` | — | yes | normal |
| Fraud | `fraud` | — | yes | normal |
| Illegal goods | `illegal_goods` | — | yes | normal |
| Spam | `spam` | — | — | normal |
| Impersonation | `impersonation` | — | — | normal |
| Other | `other` | — | — | normal |

- **Automatic first response** applies to posts and comments only, and only when the reporter
  is trusted: the account is verified and at least a day old, fewer than three of its CSAM or
  intimate-image reports were dismissed as manifestly unfounded in the last 30 days, and its
  reports aren't suspended. Other reports wait for a person, the urgent ones at the top of the
  queue. Notices from the public form never restrict content on their own.
- **Evidence copy**: see [Evidence](#evidence). A reported direct message is always copied,
  whatever the reason, because its sender can delete it at any time.
- **Queue priority**: an authority's order is also critical. Reports waiting more than 30 days
  are marked overdue and listed first.
- **Limits**: one account can file 30 reports a day, 5 of them for CSAM or intimate images.

## Decisions, statements and objections

- Every decision that removes, hides or puts content behind a warning sends its author a
  **statement of reasons**: what happened, on which ground and whether it was automated, in the
  app and by email. For CSAM, the statement is held back until an admin releases it.
- The author can **object** once per decision, within six months, while the decision is in
  force. A person decides the objection. An accepted objection restores the content.
- A reporter learns the outcome of their report, and can ask once, within six months, for a
  report dismissed as "no violation" to be checked again.

## Strikes

When the team removes content, it picks the matching violation type. Each type has fixed points
by severity, and points expire after a time that grows with the severity.

| Severity | Points | Expires after |
| --- | --- | --- |
| none | 0 | no strike recorded |
| minor | 5 | 90 days |
| moderate | 20 | 180 days |
| serious | 40 | 365 days |
| grave | 60 | 365 days |
| severe | 100 | never |

From the third strike for the same reason within 30 days, the points count one and a half
times. The score is the total of an account's active points, at most 100.

### Violation types

The first type of each reason is the default for a report with that reason. *Authorities* says
whether removed content of this type is reported: *required* by law (DSA Art. 18), or
*recommended*, where the admin decides.

| Reason | Type | Severity | Authorities |
| --- | --- | --- | --- |
| spam | Spam (`spam_single`) | minor | |
| spam | Mass spam (`spam_mass`) | moderate | |
| spam | Bot or spam-only account (`bot_account`) | severe | |
| harassment | Single insult (`insult`) | minor | |
| harassment | Targeted or repeated harassment (`harassment_targeted`) | moderate | |
| harassment | Threats, stalking or doxxing (`threat_stalking`) | serious | recommended |
| hate_speech | Derogatory generalisation about a group (`hate_derogatory`) | moderate | |
| hate_speech | Dehumanising or inciting against a group (`hate_dehumanising`) | serious | recommended |
| extremism | Glorifying Nazism/fascism, illegal symbols (`extremism_glorifying`) | grave | |
| extremism | Promoting an extremist organisation, Holocaust denial (`extremism_promotion`) | severe | recommended |
| violence | Graphic violence without context (`violence_graphic`) | moderate | |
| violence | Glorifying violence (`violence_glorifying`) | serious | |
| terrorism | Terrorist propaganda (`terror_propaganda`) | severe | recommended |
| terrorism | Concrete threat of an attack or serious violence (`terror_threat`) | severe | required |
| self_harm | Own crisis (`self_harm_crisis`) | none | |
| self_harm | Encouraging or instructing self-harm (`self_harm_encouraging`) | serious | |
| sexual_content | Sexually explicit content (`sexual_explicit`) | moderate | |
| sexual_content | Sexual harassment (`sexual_harassment`) | grave | |
| ncii | Intimate images without consent (`ncii_shared`) | serious | |
| ncii | Sextortion (`ncii_sextortion`) | severe | recommended |
| csam | Child sexual abuse material (`csam`) | severe | required |
| fraud | Scam attempt (`fraud_scam`) | moderate | |
| fraud | Phishing (`fraud_phishing`) | serious | |
| illegal_goods | Offering illegal goods (`illegal_goods`) | serious | |
| impersonation | Unlabelled parody (`impersonation_unlabelled`) | minor | |
| impersonation | Impersonating someone to deceive (`impersonation_deceptive`) | moderate | |
| other | Other violation of the Terms (`other`) | minor | |

The German labels and the criteria for each type are in `Klar/src/standing.rs` and in section 8
of the terms of use. An admin can choose another type than the report's reason, or remove
content without a strike, but only with a written justification.

## Account measures

The score suggests a measure; an admin always decides, and every measure comes with a statement
of reasons the user can object to.

| Score | Suggested measure |
| --- | --- |
| 25 | Warning |
| 50 | Suspension for 7 days |
| 75 | Suspension for 30 days |
| 100 | Permanent suspension |

- A suspension is only suggested once the account has an active warning from the last year.
  Otherwise the suggestion is a warning first. The maximum score, which only a severe
  violation reaches, is the exception.
- A suspended account can read, delete and object, but not post or change anything else. Its
  content is hidden from everyone else.
- A permanently suspended account is deleted 183 days after the decision, when the objection
  window has passed, with a reminder email 14 days before. Not while an objection is pending.
- Instead of acting against the whole account, an admin can remove parts of a profile: the
  picture, the bio, the display name, or the username through a forced rename.

## Misuse of reporting

When an admin dismisses a report or declines a rights claim, they can mark it *manifestly
unfounded*. Only those count; a report made in good faith that found nothing never does.

| Rule | Value |
| --- | --- |
| Window | 30 days |
| Suggests a warning at | 2 manifestly unfounded reports |
| Suggests a suspension of reports at | 3, after a warning |
| Suspension length | 30 days |
| A warning counts for | 180 days |

## Evidence

Reported content that is likely illegal is copied at once into an *evidence record*, so that
deleting it doesn't destroy the evidence. Every later edit adds a version.

- **What is copied**: the content and who wrote it (username and display name, no email
  address) for the reasons marked above; for a direct message, the message and the one before it
  as context.
- **Added on request**: an admin can add the author's email address and registration date, or
  for a direct message the ten messages before it. Each takes a written reason, can be added once
  per record, and only while the data still exists.
- **Storage**: files in a storage zone without a public address, text in the database. Both are
  encrypted with AES-256-GCM, and the key exists only in the backend's settings.
- **Access**: only admins, and every opening takes a written reason that is logged with who and
  when. The list of records shows no content.
- **How long**: deleted when the report is dismissed, or 183 days after a removal decision
  (`EVIDENCE_RETENTION_DAYS`). A *legal hold* keeps a record longer, for an authority or
  proceedings.
- **Reports to authorities**: the record notes that, when and to whom content was reported,
  such as CSAM to the BKA (the German Federal Criminal Police Office). The report itself is made
  outside Klar.
- An hourly job retries failed copies, encrypts text stored while no key was set, and deletes
  expired records.

## Locked accounts

| Rule | Value |
| --- | --- |
| Reset link valid for | 24 hours |
| Owner can request a new link | every 15 minutes, at most 10 times per lock |

Locking ends every session at once. Setting a new password through any reset link unlocks the
account.
