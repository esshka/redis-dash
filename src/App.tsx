import { ChangeEvent, FormEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

type SampleKey = {
  name: string;
  keyType: string;
  ttlSeconds: number | null;
};

type DashboardSnapshot = {
  serverVersion: string;
  redisMode: string;
  connectedClients: number;
  usedMemoryHuman: string;
  dbSummary: string[];
  sampleKeys: SampleKey[];
};

type ConnectionForm = {
  host: string;
  port: string;
  password: string;
};

const emptyForm: ConnectionForm = {
  host: "",
  port: "",
  password: "",
};

function formatTtl(ttlSeconds: number | null) {
  return ttlSeconds === null ? "persistent" : `${ttlSeconds}s`;
}

function App() {
  const [form, setForm] = useState<ConnectionForm>(emptyForm);
  const [snapshot, setSnapshot] = useState<DashboardSnapshot | null>(null);
  const [error, setError] = useState("");
  const [isLoading, setIsLoading] = useState(false);

  const buttonLabel = snapshot ? "Refresh" : "Connect";

  const updateField =
    (field: keyof ConnectionForm) =>
    (event: ChangeEvent<HTMLInputElement>) => {
      const { value } = event.currentTarget;
      setForm((current) => ({
        ...current,
        [field]: value,
      }));
    };

  async function loadSnapshot(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setIsLoading(true);
    setError("");

    try {
      const nextSnapshot = await invoke<DashboardSnapshot>(
        "connect_and_fetch_snapshot",
        {
          host: form.host,
          port: form.port,
          password: form.password,
        },
      );

      setSnapshot(nextSnapshot);
    } catch (error) {
      setError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsLoading(false);
    }
  }

  return (
    <main className="app-shell">
      <section className="hero">
        <p className="eyebrow">Redis Dash</p>
        <h1>Read-only Redis desktop snapshot</h1>
        <p className="subtitle">
          Connect to a standalone Redis instance and inspect the server without
          touching data.
        </p>

        <form className="connection-card" onSubmit={loadSnapshot}>
          <div className="field">
            <label htmlFor="host">Host</label>
            <input
              id="host"
              value={form.host}
              onChange={updateField("host")}
              placeholder="127.0.0.1"
              autoComplete="off"
            />
          </div>

          <div className="field">
            <label htmlFor="port">Port</label>
            <input
              id="port"
              value={form.port}
              onChange={updateField("port")}
              placeholder="6379"
              autoComplete="off"
            />
          </div>

          <div className="field">
            <label htmlFor="password">Password</label>
            <input
              id="password"
              type="password"
              value={form.password}
              onChange={updateField("password")}
              placeholder="Optional"
            />
          </div>

          <button type="submit" disabled={isLoading}>
            {isLoading ? "Loading..." : buttonLabel}
          </button>
        </form>

        {error ? (
          <p className="error-banner" role="alert">
            {error}
          </p>
        ) : null}
      </section>

      {snapshot ? (
        <>
          <section className="metric-grid">
            <article className="metric-card">
              <span>Redis version</span>
              <strong>{snapshot.serverVersion}</strong>
            </article>
            <article className="metric-card">
              <span>Mode</span>
              <strong>{snapshot.redisMode}</strong>
            </article>
            <article className="metric-card">
              <span>Connected clients</span>
              <strong>{snapshot.connectedClients}</strong>
            </article>
            <article className="metric-card">
              <span>Used memory</span>
              <strong>{snapshot.usedMemoryHuman}</strong>
            </article>
          </section>

          <section className="panel">
            <div className="panel-header">
              <h2>Database summary</h2>
            </div>
            <ul className="summary-list">
              {snapshot.dbSummary.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </section>

          <section className="panel">
            <div className="panel-header">
              <h2>Key sample</h2>
              <span className="status-note">{snapshot.sampleKeys.length} keys</span>
            </div>

            {snapshot.sampleKeys.length > 0 ? (
              <table className="key-table">
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>Type</th>
                    <th>TTL</th>
                  </tr>
                </thead>
                <tbody>
                  {snapshot.sampleKeys.map((key) => (
                    <tr key={key.name}>
                      <td>{key.name}</td>
                      <td>{key.keyType}</td>
                      <td>{formatTtl(key.ttlSeconds)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="status-note">No keys were returned from DB 0.</p>
            )}
          </section>
        </>
      ) : (
        <section className="empty-state">
          <h2>Connect to a Redis instance to load metrics</h2>
          <p>
            Use the form above to fetch a compact snapshot of version, memory,
            clients, databases, and a few keys.
          </p>
        </section>
      )}
    </main>
  );
}

export default App;
