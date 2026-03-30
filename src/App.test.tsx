import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockedInvoke = vi.mocked(invoke);

const snapshot = {
  serverVersion: "7.4.0",
  redisMode: "standalone",
  connectedClients: 4,
  usedMemoryHuman: "1.23M",
  dbSummary: ["db0: keys=2, expires=1"],
  sampleKeys: [
    {
      name: "session:123",
      keyType: "string",
      ttlSeconds: 120,
      preview: '{"userId":42,"status":"active"}',
    },
    {
      name: "jobs",
      keyType: "list",
      ttlSeconds: null,
      preview: '["welcome_email","receipt_email"]',
    },
  ],
};

const keyDetail = {
  name: "session:123",
  keyType: "string",
  ttlSeconds: 120,
  value: '{\n  "userId": 42,\n  "status": "active"\n}',
};

async function connectWith(host: string, port: string, password: string) {
  fireEvent.change(screen.getByLabelText(/host/i), {
    target: { value: host },
  });
  fireEvent.change(screen.getByLabelText(/port/i), {
    target: { value: port },
  });
  fireEvent.change(screen.getByLabelText(/password/i), {
    target: { value: password },
  });
  fireEvent.click(screen.getByRole("button", { name: /connect/i }));

  await waitFor(() =>
    expect(mockedInvoke).toHaveBeenCalledWith("connect_and_fetch_snapshot", {
      host,
      port,
      password,
    }),
  );
}

describe("App", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it("renders the connection form before a snapshot exists", () => {
    render(<App />);

    expect(screen.getByLabelText(/host/i)).toHaveValue("");
    expect(screen.getByLabelText(/port/i)).toHaveValue("");
    expect(screen.getByLabelText(/password/i)).toHaveValue("");
    expect(
      screen.getByText(/connect to a redis instance to load metrics/i),
    ).toBeInTheDocument();
  });

  it("submits connection details and renders the returned snapshot", async () => {
    mockedInvoke.mockResolvedValue(snapshot);

    render(<App />);
    await connectWith("127.0.0.1", "6379", "secret123");

    expect(await screen.findByText("7.4.0")).toBeInTheDocument();
    expect(screen.getByText("session:123")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /refresh/i })).toBeInTheDocument();
  });

  it("keeps the last snapshot visible when refresh fails", async () => {
    mockedInvoke.mockResolvedValueOnce(snapshot);
    mockedInvoke.mockRejectedValueOnce(
      new Error("Authentication failed. Check the password and try again."),
    );

    render(<App />);
    await connectWith("127.0.0.1", "6379", "secret123");

    fireEvent.click(screen.getByRole("button", { name: /refresh/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Authentication failed. Check the password and try again.",
    );
    expect(screen.getByText("session:123")).toBeInTheDocument();
  });

  it("renders previews and opens an in-panel detail view for the selected key", async () => {
    mockedInvoke.mockImplementation((command, args) => {
      if (command === "connect_and_fetch_snapshot") {
        return Promise.resolve(snapshot);
      }

      if (command === "fetch_key_details") {
        expect(args).toEqual({
          host: "127.0.0.1",
          port: "6379",
          password: "secret123",
          name: "session:123",
        });

        return Promise.resolve(keyDetail);
      }

      return Promise.reject(new Error(`Unexpected command: ${command}`));
    });

    render(<App />);
    await connectWith("127.0.0.1", "6379", "secret123");

    expect(screen.getByText('{"userId":42,"status":"active"}')).toBeInTheDocument();

    fireEvent.click(screen.getByText("session:123"));

    expect(
      await screen.findByRole("heading", { name: /selected key/i }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("session:123")).toHaveLength(2);
    expect(screen.getByText("userId")).toBeInTheDocument();
    expect(screen.getByText("42")).toBeInTheDocument();
  });
});
