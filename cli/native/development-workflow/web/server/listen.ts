export type Asked = { port: number; chosen: boolean };

export function listening<T>(asked: Asked, serve: (port: number) => T): T {
  try {
    return serve(asked.port);
  } catch (error) {
    if (asked.chosen || (error as { code?: string })?.code !== "EADDRINUSE") throw error;
    return serve(0);
  }
}
