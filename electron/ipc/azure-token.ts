import { getAzureCredentials } from './secrets.js';
import type { AzureTokenDto } from '../dto.js';

const TOKEN_TTL_MS = 9 * 60 * 1000;

interface CachedToken extends AzureTokenDto {
  expiresAt: number;
}

let cache: CachedToken | null = null;

export async function getAzureToken(): Promise<AzureTokenDto> {
  if (cache && Date.now() < cache.expiresAt) {
    return { token: cache.token, region: cache.region };
  }

  const creds = getAzureCredentials();
  if (!creds) {
    throw new Error('Azure credentials not configured');
  }

  const url = `https://${creds.region}.api.cognitive.microsoft.com/sts/v1.0/issueToken`;
  const res = await fetch(url, {
    method: 'POST',
    headers: {
      'Ocp-Apim-Subscription-Key': creds.key,
      'Content-Length': '0',
    },
  });

  if (!res.ok) {
    throw new Error(`Azure token endpoint returned ${res.status} ${res.statusText}`);
  }

  const token = await res.text();
  cache = {
    token,
    region: creds.region,
    expiresAt: Date.now() + TOKEN_TTL_MS,
  };
  return { token, region: creds.region };
}

export function clearTokenCache(): void {
  cache = null;
}
