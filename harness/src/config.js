import path from 'node:path';

export const config = Object.freeze({
  host: process.env.HARNESS_HOST ?? '127.0.0.1',
  port: Number(process.env.HARNESS_PORT ?? 443),
  outDir: process.env.OUT ?? '/out',
  tlsKeyPath: process.env.HARNESS_TLS_KEY ?? '/tls/srv.key',
  tlsCertPath: process.env.HARNESS_TLS_CERT ?? '/tls/srv.pem',
  heartbeatIntervalMs: 41_250,
  remoteAuthTimeoutMs: 120_000,
  maxLoggedBodyChars: 9_000,
  maxLoggedGatewayChars: 400,
});

export function logFilePath(outDir = config.outDir) {
  return path.join(outDir, 'requests.log');
}
