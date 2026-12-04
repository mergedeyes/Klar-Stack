"use client";

import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Flag } from "lucide-react";
import { useAuth } from "@/lib/auth-context";
import { adminReportMisuseApi, type MisuseEntry, type MisuseMeasure } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { SmartBackButton } from "@/components/SmartBackButton";

// Misuse of the reporting channels (DSA Art. 23): everyone with at least two
// manifestly unfounded reports in 30 days, or reports suspended right now.
// The page suggests a measure; the admin weighs the numbers and decides
// (Art. 23(3)). A suspension needs a warning first.

const inputClass =
  "w-full rounded-md border border-input bg-transparent px-2 py-1.5 text-sm outline-none placeholder:text-muted-foreground focus:border-ring focus:ring-1 focus:ring-ring";

const who = (e: MisuseEntry) => (e.user_id ? { user_id: e.user_id } : { email: e.email ?? "" });
const keyOf = (e: MisuseEntry) => e.user_id ?? `email:${e.email}`;

function EntryCard({ entry, onDone, onError }: { entry: MisuseEntry; onDone: () => void; onError: (m: string) => void }) {
  const r = entry.record;
  const [measure, setMeasure] = useState<MisuseMeasure>(r.suggestion ?? (r.warned_at ? "suspension" : "warning"));
  const [explanation, setExplanation] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const share = r.total > 0 ? Math.round((r.unfounded / r.total) * 100) : 0;

  const run = async (action: () => Promise<void>, confirmText: string) => {
    if (!window.confirm(confirmText)) return;
    setBusy(true);
    try {
      await action();
      onDone();
    } catch (err) {
      onError(err instanceof Error ? err.message : "Failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-2 rounded-lg border border-border p-3 text-sm">
      <div className="flex flex-wrap items-baseline gap-2">
        {entry.username ? (
          <Link href={`/admin/standing/${entry.username}`} className="font-semibold underline">
            @{entry.username}
          </Link>
        ) : (
          <span className="font-semibold">{entry.email}</span>
        )}
        <span className="text-xs text-muted-foreground">{entry.user_id ? "account" : "public forms (by email)"}</span>
      </div>
      <p>
        {r.unfounded} of {r.total} reports in the last 30 days manifestly unfounded ({share}%)
        {r.warned_at && (
          <>
            {" "}· warned {new Date(r.warned_at).toLocaleDateString()}, {r.unfounded_since_warning} unfounded since
          </>
        )}
      </p>
      {r.suspended_until ? (
        <div className="space-y-2">
          <p className="text-amber-800 dark:text-amber-400">
            Reports suspended until {new Date(r.suspended_until).toLocaleString()}
          </p>
          <input
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="Why end it early? (required, internal)"
            maxLength={1000}
            className={inputClass}
          />
          <Button
            size="sm"
            variant="outline"
            disabled={busy || !note.trim()}
            onClick={() => run(() => adminReportMisuseApi.lift(who(entry), note), "End the suspension now?")}
          >
            End suspension early
          </Button>
        </div>
      ) : (
        <div className="space-y-2">
          {r.suggestion && <p className="text-xs text-muted-foreground">Suggested: {r.suggestion}</p>}
          <div className="flex flex-wrap gap-3">
            {(["warning", "suspension"] as const).map((m) => (
              <label key={m} className="flex items-center gap-1.5">
                <input type="radio" checked={measure === m} onChange={() => setMeasure(m)} disabled={busy} />
                {m === "warning" ? "Warning" : "Suspend reports for 30 days"}
              </label>
            ))}
          </div>
          <textarea
            value={explanation}
            onChange={(e) => setExplanation(e.target.value)}
            placeholder="Explanation for the person (optional, added to the statement): what the reports were about, why they were manifestly unfounded"
            maxLength={2000}
            rows={2}
            className={inputClass}
          />
          <Button
            size="sm"
            variant={measure === "suspension" ? "destructive" : "default"}
            disabled={busy}
            onClick={() =>
              run(
                () => adminReportMisuseApi.measure(who(entry), measure, explanation),
                measure === "warning"
                  ? "Warn them? They get a statement of reasons they can object to."
                  : "Suspend their reports for 30 days? CSAM and terrorism reports still get through. They get a statement of reasons they can object to."
              )
            }
          >
            {measure === "warning" ? "Warn" : "Suspend reports"}
          </Button>
        </div>
      )}
    </div>
  );
}

export default function AdminReportMisusePage() {
  const { user, loading: authLoading } = useAuth();
  const router = useRouter();
  const [list, setList] = useState<MisuseEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!authLoading && !user) router.push("/login");
  }, [user, authLoading, router]);

  const load = useCallback(() => {
    adminReportMisuseApi.list()
      .then(setList)
      .catch((err) => setError(err instanceof Error ? err.message : "Failed to load"));
  }, []);

  useEffect(() => {
    if (user) load();
  }, [user, load]);

  if (authLoading || !user) return null;

  return (
    <div className="flex-1 bg-background">
      <header className="sticky top-safe z-10 flex h-14 items-center gap-3 border-b border-border bg-background/80 px-4 backdrop-blur">
        <SmartBackButton />
        <span className="font-semibold">Report misuse</span>
      </header>

      <main className="mx-auto max-w-2xl px-4 py-4">
        {error && <div className="mb-4 rounded-md bg-destructive/10 px-3 py-2 text-sm text-destructive">{error}</div>}
        <p className="mb-4 text-xs text-muted-foreground">
          Only reports dismissed (or rights claims declined) as manifestly unfounded count. Weigh the number, the share,
          how grave the reports were and whether they look deliberate before deciding.
        </p>
        {list === null && !error && (
          <div className="py-16 text-center text-sm text-muted-foreground animate-pulse">Loading…</div>
        )}
        {list && list.length === 0 && (
          <div className="py-16 text-center">
            <Flag size={32} className="mx-auto mb-3 text-muted-foreground" />
            <p className="text-sm text-muted-foreground">Nobody has two manifestly unfounded reports in the last 30 days</p>
          </div>
        )}
        <div className="space-y-3">
          {list?.map((e) => (
            <EntryCard key={keyOf(e)} entry={e} onDone={() => { setError(null); load(); }} onError={setError} />
          ))}
        </div>
      </main>
    </div>
  );
}
