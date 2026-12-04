import { QueryProvider } from "@/components/query-provider";
import type { Metadata } from "next";
import type { ReactNode } from "react";
import "./globals.css";

export const metadata: Metadata = {
  title: "Execution Intelligence | Hyperliquid TCA",
  description:
    "Historical transaction cost analysis for Hyperliquid perpetual TWAP executions.",
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body>
        <QueryProvider>{children}</QueryProvider>
      </body>
    </html>
  );
}
