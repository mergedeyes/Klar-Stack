# Change the terms or the privacy policy

Existing users must learn about a change to the terms of use (*Nutzungsbedingungen*) or the
privacy policy (*Datenschutzerklärung*). So every such change comes with a *notice*: a short
summary that Klar shows in the app and sends by email once the new page is live. CI refuses the
change without one.

## Steps

1. Edit the page:
   - Terms: `klar-web/src/app/nutzungsbedingungen/page.tsx`
   - Privacy policy: `klar-web/src/app/datenschutz/page.tsx`

   Leave the *Stand* date alone. The frontend deploy sets it from the date of the last change.

2. Add a notice file in `klar-web/legal-updates/`. Its name is the date and a short slug in
   lowercase letters, digits and hyphens, such as `2026-12-13-beweiskopien-verschluesselt.md`.
   It looks like this:

   ```markdown
   documents: privacy
   ---
   Gesicherte Kopien gemeldeter Inhalte sind jetzt vollständig verschlüsselt. …

   - Die Datenschutzerklärung beschreibt jetzt genauer, wo die Kopie liegt: …
   ```

   - `documents:` names what changed: `terms`, `privacy`, or `terms, privacy`.
   - The summary is in plain German. It says what changes in the terms or the privacy policy,
     and what that means for people's data and rights.
   - It doesn't announce features ("Du kannst jetzt …" belongs in
     [What's new](whats-new.md)).
   - It names no next step. The app and the email add "Du musst nichts tun." or ask to accept,
     and the check rejects a summary that says it itself.

3. Run the check that CI runs:

   ```sh
   python3 .github/scripts/legal_notices.py check origin/main HEAD
   ```

4. Open the pull request. The *Legal notices* workflow runs the same check. For a typo fix that
   needs no notice, add the label `legal: no notice` to the pull request.

5. Merge. The frontend deploy then:
   1. waits for the backend deploy of the same commit, if there is one;
   2. waits until the live pages show the new *Stand* date;
   3. sends every notice file to the backend, which publishes each one once.

## What users see

- Every account created before the notice sees it on its next visit.
- A change to the terms has to be accepted. The acceptance is stored as proof.
- A change to the privacy policy only has to be acknowledged.
- Accounts with a verified address also get the notice by email.

## When you add a sub-processor

A *sub-processor* is a company that processes personal data for Klar, such as the host or the
email provider. A new one goes into the privacy policy, and with it a notice.
