import { ChangeEvent, FormEvent, KeyboardEvent, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

type SampleKey = {
  name: string;
  keyType: string;
  ttlSeconds: number | null;
  preview: string;
};

type DashboardSnapshot = {
  serverVersion: string;
  redisMode: string;
  connectedClients: number;
  usedMemoryHuman: string;
  dbSummary: string[];
  sampleKeys: SampleKey[];
};

type KeyDetails = {
  name: string;
  keyType: string;
  ttlSeconds: number | null;
  value: string;
};

type ConnectionForm = {
  host: string;
  port: string;
  password: string;
};

type StructuredValue = {
  columns: string[];
  rows: string[][];
};

const emptyForm: ConnectionForm = {
  host: "",
  port: "",
  password: "",
};

function formatTtl(ttlSeconds: number | null) {
  return ttlSeconds === null ? "persistent" : `${ttlSeconds}s`;
}

function formatDetailCell(value: unknown) {
  if (value === null || value === undefined) {
    return "";
  }

  if (typeof value === "string") {
    return value;
  }

  if (typeof value === "number" || typeof value === "boolean") {
    return String(value);
  }

  return JSON.stringify(value);
}

function parseStructuredValue(value: string): StructuredValue | null {
  let parsed: unknown;

  try {
    parsed = JSON.parse(value);
  } catch {
    return null;
  }

  if (Array.isArray(parsed)) {
    const objectRows = parsed.every(
      (entry) => entry !== null && typeof entry === "object" && !Array.isArray(entry),
    );

    if (objectRows) {
      const columns = Array.from(
        new Set(
          parsed.flatMap((entry) => Object.keys(entry as Record<string, unknown>)),
        ),
      );

      return {
        columns,
        rows: parsed.map((entry) =>
          columns.map((column) =>
            formatDetailCell((entry as Record<string, unknown>)[column]),
          ),
        ),
      };
    }

    return {
      columns: ["#", "Value"],
      rows: parsed.map((entry, index) => [String(index), formatDetailCell(entry)]),
    };
  }

  if (parsed !== null && typeof parsed === "object") {
    return {
      columns: ["Field", "Value"],
      rows: Object.entries(parsed as Record<string, unknown>).map(([field, entry]) => [
        field,
        formatDetailCell(entry),
      ]),
    };
  }

  return null;
}

function App() {
  const [form, setForm] = useState<ConnectionForm>(emptyForm);
  const [snapshot, setSnapshot] = useState<DashboardSnapshot | null>(null);
  const [error, setError] = useState("");
  const [isLoading, setIsLoading] = useState(false);
  const [selectedKeyName, setSelectedKeyName] = useState<string | null>(null);
  const [selectedKeyDetails, setSelectedKeyDetails] = useState<KeyDetails | null>(
    null,
  );
  const [detailError, setDetailError] = useState("");
  const [isDetailLoading, setIsDetailLoading] = useState(false);

  const buttonLabel = snapshot ? "Refresh" : "Connect";
  const structuredValue = selectedKeyDetails
    ? parseStructuredValue(selectedKeyDetails.value)
    : null;

  const updateField =
    (field: keyof ConnectionForm) =>
    (event: ChangeEvent<HTMLInputElement>) => {
      const { value } = event.currentTarget;
      setForm((current) => ({
        ...current,
        [field]: value,
      }));
    };

  function closeDrawer() {
    setSelectedKeyName(null);
    setSelectedKeyDetails(null);
    setDetailError("");
    setIsDetailLoading(false);
  }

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
      closeDrawer();
    } catch (error) {
      setError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsLoading(false);
    }
  }

  async function openKeyDetails(name: string) {
    setSelectedKeyName(name);
    setSelectedKeyDetails(null);
    setDetailError("");
    setIsDetailLoading(true);

    try {
      const details = await invoke<KeyDetails>("fetch_key_details", {
        host: form.host,
        port: form.port,
        password: form.password,
        name,
      });

      setSelectedKeyDetails(details);
    } catch (error) {
      setDetailError(error instanceof Error ? error.message : String(error));
    } finally {
      setIsDetailLoading(false);
    }
  }

  function handleRowKeyDown(
    event: KeyboardEvent<HTMLTableRowElement>,
    keyName: string,
  ) {
    if (event.key !== "Enter" && event.key !== " ") {
      return;
    }

    event.preventDefault();
    void openKeyDetails(keyName);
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
                    <th>Preview</th>
                  </tr>
                </thead>
                <tbody>
                  {snapshot.sampleKeys.map((key) => (
                    <tr
                      key={key.name}
                      className={`key-row${
                        selectedKeyName === key.name ? " is-selected" : ""
                      }`}
                      onClick={() => void openKeyDetails(key.name)}
                      onKeyDown={(event) => handleRowKeyDown(event, key.name)}
                      tabIndex={0}
                    >
                      <td className="key-name">{key.name}</td>
                      <td>{key.keyType}</td>
                      <td>{formatTtl(key.ttlSeconds)}</td>
                      <td className="key-preview">{key.preview}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="status-note">No keys were returned from DB 0.</p>
            )}

            {selectedKeyName ? (
              <section className="detail-panel">
                <div className="panel-header detail-header">
                  <div className="detail-title-group">
                    <h3>Selected key</h3>
                    <p className="detail-key-name">
                      {selectedKeyDetails?.name ?? selectedKeyName}
                    </p>
                  </div>
                  <button
                    type="button"
                    className="detail-clear"
                    onClick={closeDrawer}
                  >
                    Clear
                  </button>
                </div>

                {selectedKeyDetails ? (
                  <div className="detail-meta">
                    <span>Type: {selectedKeyDetails.keyType}</span>
                    <span>TTL: {formatTtl(selectedKeyDetails.ttlSeconds)}</span>
                  </div>
                ) : null}

                {isDetailLoading ? (
                  <p className="status-note">Loading full value...</p>
                ) : null}

                {detailError ? (
                  <p className="error-banner" role="alert">
                    {detailError}
                  </p>
                ) : null}

                {selectedKeyDetails && structuredValue ? (
                  structuredValue.rows.length > 0 ? (
                    <div className="detail-table-shell">
                      <table className="detail-table">
                        <thead>
                          <tr>
                            {structuredValue.columns.map((column) => (
                              <th key={column}>{column}</th>
                            ))}
                          </tr>
                        </thead>
                        <tbody>
                          {structuredValue.rows.map((row, index) => (
                            <tr key={`${selectedKeyDetails.name}-${index}`}>
                              {row.map((cell, cellIndex) => (
                                <td key={`${selectedKeyDetails.name}-${index}-${cellIndex}`}>
                                  {cell}
                                </td>
                              ))}
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : (
                    <p className="status-note">This value is empty.</p>
                  )
                ) : null}

                {selectedKeyDetails && !structuredValue ? (
                  <pre className="detail-value">{selectedKeyDetails.value}</pre>
                ) : null}
              </section>
            ) : null}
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
