// Checks crates.io's official sparse index so that publishing is idempotent
// and the uploaded archive is the staged one.
//
// `check` prints `publish=true` when the version is missing, `publish=false`
// when the index already has it unyanked with the staged checksum, and fails
// on a yanked version or another checksum. `verify` waits for the uploaded
// version to appear in the index with the staged checksum.
//
// Like `release_contract.ts`, this file imports only Node.js built-in modules
// and runs with `node` alone in the publishing job.

import Process from 'node:process'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

// The crates that the release workflows may look up.
export const PublishedCrates: ReadonlySet<string> = new Set(['aluminium-dsl-forge', 'online-dsl-forge'])

const IndexOrigin = 'https://index.crates.io'
const MaxIndexBytes = 4 * 1024 * 1024
const DigestPattern = /^[0-9a-f]{64}$/
const UserAgent = 'aluminium-dsl-forge-release'
const VerifyAttempts = 15

export type IndexEntry = {
  name: string
  vers: string
  cksum: string
  yanked: boolean
}

export function indexUrl(crate: string): string {
  if (!PublishedCrates.has(crate)) {
    throw new Error(`unexpected crate name: ${crate}`)
  }

  const name = crate.toLowerCase()
  let prefix: string

  if (name.length <= 2) {
    prefix = String(name.length)
  } else if (name.length === 3) {
    prefix = `3/${name.slice(0, 1)}`
  } else {
    prefix = `${name.slice(0, 2)}/${name.slice(2, 4)}`
  }

  return `${IndexOrigin}/${prefix}/${name}`
}

function isIndexEntry(value: unknown, crate: string): value is IndexEntry {
  if (typeof value !== 'object' || value === null) {
    return false
  }

  const entry = value as Record<string, unknown>
  return entry.name === crate &&
    typeof entry.vers === 'string' &&
    typeof entry.cksum === 'string' &&
    DigestPattern.test(entry.cksum) &&
    typeof entry.yanked === 'boolean'
}

export function parseIndex(crate: string, text: string): IndexEntry[] {
  const entries: IndexEntry[] = []

  for (const line of text.split('\n')) {
    if (line.trim() === '') {
      continue
    }

    const value: unknown = JSON.parse(line)
    if (!isIndexEntry(value, crate)) {
      throw new Error('crates.io index returned an invalid entry')
    }

    entries.push(value)
  }

  return entries
}

export function findVersion(entries: IndexEntry[], version: string): IndexEntry | undefined {
  const matches = entries.filter(entry => entry.vers === version)

  if (matches.length > 1) {
    throw new Error('crates.io index returned several entries for the same version')
  }

  return matches[0]
}

// Whether the staged archive still has to be uploaded.
export function needsPublish(entry: IndexEntry | undefined, digest: string): boolean {
  if (entry === undefined) {
    return true
  }

  if (entry.yanked || entry.cksum !== digest) {
    throw new Error('the crates.io version is yanked or has another archive checksum')
  }

  return false
}

async function readLimited(response: Response): Promise<string> {
  const declared = Number(response.headers.get('content-length') ?? '0')

  if (declared > MaxIndexBytes || response.body === null) {
    throw new Error('crates.io index response is missing or exceeds the response limit')
  }

  const chunks: Uint8Array[] = []
  let size = 0

  for await (const chunk of response.body) {
    size += chunk.byteLength
    if (size > MaxIndexBytes) {
      throw new Error('crates.io index response exceeds the response limit')
    }
    chunks.push(chunk)
  }

  return new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks))
}

export async function fetchIndex(crate: string): Promise<IndexEntry[]> {
  const url = indexUrl(crate)
  const response = await fetch(url, {
    headers: { 'User-Agent': UserAgent },
    redirect: 'error',
    signal: AbortSignal.timeout(10_000)
  })

  if (response.status === 404) {
    await response.body?.cancel()
    return []
  }

  if (response.status !== 200 || response.url !== url) {
    await response.body?.cancel()
    throw new Error(`unexpected crates.io index response: ${response.status}`)
  }

  const text = await readLimited(response)
  if (text.trim() === '') {
    throw new Error('crates.io index returned an empty document')
  }

  return parseIndex(crate, text)
}

function checkArguments(crate: string, version: string, digest: string): void {
  indexUrl(crate)

  if (!/^[0-9A-Za-z.+-]{1,64}$/.test(version)) {
    throw new Error(`invalid version: ${version}`)
  }

  if (!DigestPattern.test(digest)) {
    throw new Error('invalid expected archive digest')
  }
}

export async function main(argv: string[]): Promise<number> {
  const [action, crate, version, digest] = argv

  if (argv.length !== 4 || (action !== 'check' && action !== 'verify')) {
    console.error('usage: release_registry.ts check|verify CRATE VERSION SHA256')
    return 2
  }

  try {
    checkArguments(crate, version, digest)

    if (action === 'check') {
      const publish = needsPublish(findVersion(await fetchIndex(crate), version), digest)
      console.log(`publish=${String(publish)}`)
      return 0
    }

    // About 10 minutes in all: the index is served with `max-age=600`. A
    // failed lookup is retried; a yanked version or another checksum is not.
    for (let attempt = 0; attempt < VerifyAttempts; attempt++) {
      if (attempt > 0) {
        await sleep(Math.min(2 ** attempt, 60) * 1000)
      }

      let entries: IndexEntry[]
      try {
        entries = await fetchIndex(crate)
      } catch (error) {
        console.error(`crates.io index lookup failed, retrying: ${error instanceof Error ? error.message : String(error)}`)
        continue
      }

      const entry = findVersion(entries, version)
      if (entry !== undefined) {
        needsPublish(entry, digest)
        console.error(`${crate} ${version} is in the crates.io index with checksum ${digest}`)
        return 0
      }
    }

    throw new Error('the published version did not appear in the official crates.io index')
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error))
    return 1
  }
}

if (Process.argv[1] !== undefined && import.meta.url === pathToFileURL(Process.argv[1]).href) {
  Process.exitCode = await main(Process.argv.slice(2))
}
