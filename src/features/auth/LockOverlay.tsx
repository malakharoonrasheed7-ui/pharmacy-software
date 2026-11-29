import { useState, type FormEvent } from "react";
import { Lock, LogOut } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { authApi, IpcError } from "@/lib/ipc";
import type { SessionUser } from "@/types/core";

export function LockOverlay({
  session,
  onUnlocked,
  onLoggedOut,
}: {
  session: SessionUser;
  onUnlocked: (updated: SessionUser) => void;
  onLoggedOut: () => void;
}) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const handleUnlock = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const unlocked = await authApi.unlockSession(password);
      setPassword("");
      onUnlocked(unlocked);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Unlock failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleLogout = async () => {
    await authApi.logout();
    onLoggedOut();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4 backdrop-blur-[1px]">
      <div className="w-full max-w-xs rounded-md border border-border bg-white shadow-lg">
        <div className="flex items-center gap-2.5 border-b border-border px-4 py-3">
          <div className="flex h-7 w-7 items-center justify-center rounded bg-amber-100 text-amber-700">
            <Lock className="h-3.5 w-3.5" />
          </div>
          <div>
            <h2 className="text-xs font-semibold text-ink">Session Locked</h2>
            <p className="text-2xs text-ink-muted">
              {session.fullName} (@{session.username})
            </p>
          </div>
        </div>

        <form onSubmit={handleUnlock} className="space-y-3 p-4">
          {error && (
            <div className="rounded border border-red-200 bg-red-50 px-2.5 py-1.5 text-2xs text-red-700">
              {error}
            </div>
          )}

          <Input
            label="Password to Unlock"
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoFocus
            required
          />

          <div className="flex items-center justify-between gap-2">
            <Button type="button" variant="ghost" size="sm" onClick={handleLogout}>
              <LogOut className="h-3.5 w-3.5" />
              Switch User
            </Button>
            <Button type="submit" size="sm" disabled={loading}>
              {loading ? "Verifying..." : "Unlock"}
            </Button>
          </div>
        </form>
      </div>
    </div>
  );
}
