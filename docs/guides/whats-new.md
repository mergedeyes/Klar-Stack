# Announce changes in "What's new"

"What's new" tells users what changed, in German and English. The newest entry opens once over
the feed for every account that signed up before its date and hasn't seen it yet. The page
`/whats-new` lists all entries. Add an entry when a set of changes is worth telling people
about, not with every pull request.

## Steps

1. Open `klar-web/src/whats-new/releases.ts`.

2. Add the new entry at the top of `RELEASES`:

   ```ts
   {
     id: "2026-12-20",
     en: {
       items: [
         {
           title: "Pick who sees your posts",
           text: "Make your account private in Settings.",
           href: "/settings",
         },
       ],
     },
     de: {
       items: [
         {
           title: "Wähle, wer deine Beiträge sieht",
           text: "Stelle dein Konto in den Einstellungen auf privat.",
           href: "/settings",
         },
       ],
     },
   },
   ```

   | Field | Meaning |
   | --- | --- |
   | `id` | The release date, `YYYY-MM-DD`. A second entry on the same day gets `-b`, a third `-c`. Ids are compared as text, so they must sort by date; the backend checks the format. |
   | `en`, `de` | The texts in English and German, each with the same items. |
   | `title` | One short line. |
   | `text` | One or two sentences: what changed and where to find it. |
   | `href` | Optional. A page where people can try it, such as a settings page. |

3. Check the file with `npx tsc --noEmit` in `klar-web`.

4. Write about what people can do, in their words, not about how it was built. A change to the
   terms or the privacy policy is announced through a [notice](legal-changes.md) instead.
