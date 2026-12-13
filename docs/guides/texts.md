# Change a text or its translation

Klar's interface is in German and English. Pages follow the browser's language until the user
picks one under **Settings → Language and app icon**. The backend answers in the same language:
the frontend sends it with every request (`Accept-Language`).

## Texts on pages

1. Find the text in `klar-web/messages/en.json`. The keys are grouped by area, such as `post` or
   `settings`.

2. Change it there and under the same key in `klar-web/messages/de.json`. A new text gets a new
   key in both files.

3. In a component, read it with next-intl:

   ```tsx
   const t = useTranslations("post");
   return <span>{t("edited")}</span>;
   ```

   Server components use `await getTranslations("post")` instead.

4. Run `npx tsc --noEmit` in `klar-web`. It fails when `de.json` lacks a key that `en.json` has,
   so a missing German text can't reach a page as a raw key.

## Error messages and emails from the backend

- Handlers write their error messages in English. The German version goes into the `CATALOG`
  list in `Klar/src/i18n.rs`, as a pair of English and German text. `{}` stands for a value
  that is filled in at run time, in the same order in both texts.
- A message missing from the list is shown in English.
- Emails are written in both languages in `Klar/src/email.rs`. Each account gets them in the
  language it last used in the app.

## Not translated

- The legal pages (Impressum, terms, privacy policy, transparency page) are in German only.
  English versions are *not yet* written.
- Legal-update notices are in German only, like the pages they summarise.
