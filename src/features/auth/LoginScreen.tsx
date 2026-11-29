import { useState, type FormEvent } from "react";
import { LockKeyhole, Shield } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { authApi, IpcError } from "@/lib/ipc";
import type { PharmacyProfile, SessionUser } from "@/types/core";

export function LoginScreen({
  pharmacy,
  onLoggedIn,
}: {
  pharmacy: PharmacyProfile | null;
  onLoggedIn: (session: SessionUser) => void;
}) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setLoading(true);
    try {
      const session = await authApi.login({ username: username.trim(), password });
      onLoggedIn(session);
    } catch (err) {
      setError(err instanceof IpcError ? err.message : "Sign-in failed.");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center bg-surface-muted p-4">
      <div className="w-full max-w-sm rounded-md border border-border bg-white shadow-sm">
        <div className="border-b border-border px-5 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded bg-accent text-white">
              <Shield className="h-4 w-4" />
            </div>
            <div className="min-w-0">
              <h1 className="truncate text-sm font-semibold text-ink">
                {pharmacy?.name ?? "PharmaDesk"}
              </h1>
              <p className="text-2xs text-ink-muted">
                Offline Pharmacy Management • Sign In
              </p>
            </div>
          </div>
        </div>

        <form onSubmit={handleSubmit} className="space-y-3 p-5">
          {error && (
            <div className="rounded border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
              {error}
            </div>
          )}

          <Input
            label="Username"
            placeholder="Enter username"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            autoComplete="username"
            autoFocus
            required
          />
          <Input
            label="Password"
            type="password"
            placeholder="Enter password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="current-password"
            required
          />

          <Button type="submit" className="w-full" disabled={loading}>
            <LockKeyhole className="h-3.5 w-3.5" />
            {loading ? "Signing In..." : "Sign In"}
          </Button>
        </form>

        <div className="flex items-center justify-between border-t border-border bg-surface-muted px-5 py-2 text-2xs text-ink-muted">
          <span>Local Database Mode</span>
          <span>{pharmacy?.timezone ?? "Asia/Karachi"}</span>
        </div>
      </div>
    </div>
  );
}
