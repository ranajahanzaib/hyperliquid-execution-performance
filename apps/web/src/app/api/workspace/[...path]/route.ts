import { NextResponse } from "next/server";

export const dynamic = "force-dynamic";

type Context = { params: Promise<{ path: string[] }> };

async function forward(request: Request, context: Context) {
  const { path } = await context.params;
  const allowed =
    (path.length === 1 && ["metadata", "compare"].includes(path[0])) ||
    (path.length === 2 && path[0] === "markets") ||
    (path.length === 3 && path[0] === "executions" &&
      ["replay", "fills", "markouts", "trajectory", "benchmarks"].includes(path[2]));
  if (!allowed || (request.method === "POST" && path.join("/") !== "compare")) {
    return NextResponse.json({ error: "Unknown endpoint" }, { status: 404 });
  }
  const base = process.env.EXECUTION_API_URL ?? "http://127.0.0.1:8080";
  const url = `${base}/api/v1/${path.map(encodeURIComponent).join("/")}${new URL(request.url).search}`;
  try {
    const response = await fetch(url, {
      method: request.method,
      cache: "no-store",
      ...(request.method === "POST" ? {
        headers: { "content-type": "application/json" },
        body: await request.text(),
      } : {}),
    });
    return NextResponse.json(await response.json(), { status: response.status });
  } catch {
    return NextResponse.json({ error: "Execution API is unavailable" }, { status: 503 });
  }
}

export const GET = forward;
export const POST = forward;
