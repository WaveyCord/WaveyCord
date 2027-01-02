import fs from 'node:fs';
import { logFilePath } from './config.js';

export function createLogger(filePath = logFilePath()) {
  return (...parts) => {
    fs.appendFileSync(filePath, `${parts.join(' ')}\n`);
  };
}
