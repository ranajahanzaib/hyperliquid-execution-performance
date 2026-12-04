import { NextResponse } from "next/server";

export const dynamic = "force-dynamic";

export async function GET(
  request: Request,
  context: { params: Promise<{ id: string }> },
) {
  const base = process.env.EXECUTION_API_URL ?? "http://127.0.0.1:8080";
  const { id } = await context.params;
  const query = new URL(request.url).search;
  try {
    const response = await fetch(
      `${base}/api/v1/executions/${encodeURIComponent(id)}${query}`,
      { cache: "no-store" },
    );
    const body = await response.json();
    return NextResponse.json(body, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "Execution API is unavailable" },
      { status: 503 },
    );
  }
}
