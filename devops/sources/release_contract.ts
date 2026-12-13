// The release contract of `aluminium-dsl-forge`.
//
// Git always holds the fixed development version `0.0.0-dev` and
// `publish = false`. A release stages the version of a signed tag in a
// disposable worktree, packages the crate there, and reports the archive's
// SHA-256 digest, so that the publishing job can reproduce the same bytes
// before it asks crates.io for a Trusted Publishing token.
//
// This file imports only Node.js built-in modules and uses only erasable
// TypeScript syntax: the publishing job runs it with `node` alone, without
// installing any npm package while it holds `id-token: write`.

import * as ChildProcess from 'node:child_process'
import * as Crypto from 'node:crypto'
import * as Fs from 'node:fs'
import * as Path from 'node:path'
import Process from 'node:process'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'

export const CrateName = 'aluminium-dsl-forge'
export const DevelopmentVersion = '0.0.0-dev'
export const CanonicalRepository = 'OxiBelt/aluminium-dsl-forge'
export const ManifestPath = 'source/Cargo.toml'
export const LockfilePath = 'Cargo.lock'
export const MetadataPaths: readonly string[] = [ManifestPath, LockfilePath]
export const PackageCheckVersion = '0.0.0'
// Commits without this file predate the contract and keep the former `0.0.0`.
export const ContractPath = 'devops/sources/release_contract.ts'
// The former name of the crate: a re-export crate with a fixed version, which
// the release of the same version publishes once.
export const DeprecatedCrateName = 'online-dsl-forge'
export const DeprecatedCratePath = 'deprecated/online-dsl-forge'
export const DeprecatedManifestPath = `${DeprecatedCratePath}/Cargo.toml`
const CratesIoSource = 'registry+https://github.com/rust-lang/crates.io-index'

const CanonicalOrigins = new Set([
  `https://github.com/${CanonicalRepository}`,
  `https://github.com/${CanonicalRepository}.git`,
  `git@github.com:${CanonicalRepository}.git`
])
const MaxArchiveBytes = 10_000_000
const MaxNotesBytes = 32 * 1024
const ReleaseVersionPattern = /^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-(?:alpha|beta|rc)\.[1-9][0-9]*)?$/
const FullShaPattern = /^[0-9a-f]{40}$/
const HeaderPattern = /^\s*\[\[?[^\]]*\]\]?\s*(?:#.*)?$/

export const RepositoryRoot = Path.resolve(Path.dirname(fileURLToPath(import.meta.url)), '..', '..')

export type PublishSetting = false | 'crates-io'

export type ManifestPackage = {
  name: string
  version: string
  publish: PublishSetting
}

type TomlSection = {
  header: string
  lines: string[]
  start: number
  end: number
}

export function isReleaseVersion(version: string): boolean {
  return ReleaseVersionPattern.test(version)
}

export function isPrerelease(version: string): boolean {
  return isReleaseVersion(version) && version.includes('-')
}

function normalizeNewlines(content: string): string {
  return content.replace(/\r\n/g, '\n')
}

// Splits a TOML document into its top-level tables. The committed manifest
// and lockfile only need the `[package]` table and the `[[package]]` array,
// whose keys this contract reads as plain `key = value` lines; anything it
// cannot read that way is an error, never a guess.
// Each section spans the lines [start, end) of the document, header included.
function tomlSections(content: string): TomlSection[] {
  const lines = normalizeNewlines(content).split('\n')
  const sections: TomlSection[] = [{ header: '', lines: [], start: 0, end: lines.length }]

  lines.forEach((line, index) => {
    if (HeaderPattern.test(line)) {
      sections[sections.length - 1].end = index
      sections.push({ header: line.replace(/#.*$/, '').trim(), lines: [], start: index, end: lines.length })
    } else {
      sections[sections.length - 1].lines.push(line)
    }
  })

  return sections
}

function keyValues(section: TomlSection, key: string): string[] {
  const pattern = new RegExp(`^${key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*=\\s*(.*?)\\s*$`)
  const values: string[] = []

  for (const line of section.lines) {
    const match = pattern.exec(line)
    if (match !== null) {
      values.push(match[1])
    }
  }

  return values
}

function basicString(value: string, label: string): string {
  const match = /^"([^"\\]*)"$/.exec(value)

  if (match === null) {
    throw new Error(`${label} must be a plain double-quoted string`)
  }

  return match[1]
}

function singleValue(section: TomlSection, key: string, label: string): string {
  const values = keyValues(section, key)

  if (values.length !== 1) {
    throw new Error(`${label} must set ${key} exactly once`)
  }

  return values[0]
}

function singleSection(sections: TomlSection[], header: string): TomlSection {
  const matches = sections.filter(section => section.header === header)

  if (matches.length !== 1) {
    throw new Error(`manifest must contain exactly one ${header} table`)
  }

  return matches[0]
}

export function packageIdentity(content: string): { name: string, version: string } {
  const section = singleSection(tomlSections(content), '[package]')
  return {
    name: basicString(singleValue(section, 'name', '[package]'), '[package] name'),
    version: basicString(singleValue(section, 'version', '[package]'), '[package] version')
  }
}

export function parseManifestPackage(content: string): ManifestPackage {
  const section = singleSection(tomlSections(content), '[package]')
  const { name, version } = packageIdentity(content)
  const publishValue = singleValue(section, 'publish', '[package]')
  let publish: PublishSetting

  if (publishValue === 'false') {
    publish = false
  } else if (publishValue === '["crates-io"]') {
    publish = 'crates-io'
  } else {
    throw new Error('[package] publish must be false or ["crates-io"]')
  }

  return { name, version, publish }
}

// The versions and sources of every lockfile package with this name.
export function lockedPackages(content: string, name: string): Array<{ version: string, source: string | undefined }> {
  return tomlSections(content)
    .filter(section => {
      const names = keyValues(section, 'name')
      return section.header === '[[package]]' && names.length === 1 && names[0] === `"${name}"`
    })
    .map(section => {
      const sources = keyValues(section, 'source')
      if (sources.length > 1) {
        throw new Error(`lockfile ${name} sets source more than once`)
      }

      return {
        version: basicString(singleValue(section, 'version', `lockfile ${name}`), `lockfile ${name} version`),
        source: sources.length === 0 ? undefined : basicString(sources[0], `lockfile ${name} source`)
      }
    })
}

export function lockedPackageVersion(content: string, name: string): string {
  const matches = tomlSections(content).filter(section => {
    const names = keyValues(section, 'name')
    return section.header === '[[package]]' &&
      names.length === 1 &&
      names[0] === `"${name}"` &&
      keyValues(section, 'source').length === 0
  })

  if (matches.length !== 1) {
    throw new Error(`lockfile must contain exactly one local ${name} package`)
  }

  return basicString(singleValue(matches[0], 'version', `lockfile ${name}`), `lockfile ${name} version`)
}

export function checkMetadata(
  read: (path: string) => string,
  version: string,
  publish: PublishSetting
): void {
  for (const path of MetadataPaths) {
    try {
      const content = read(path)

      if (path === ManifestPath) {
        const manifest = parseManifestPackage(content)

        if (manifest.name !== CrateName) {
          throw new Error(`expected package ${CrateName}`)
        }

        if (manifest.publish !== publish) {
          throw new Error(`expected publish = ${publish === false ? 'false' : '["crates-io"]'}`)
        }

        if (manifest.version !== version) {
          throw new Error(`expected ${CrateName} version ${version}`)
        }
      } else if (lockedPackageVersion(content, CrateName) !== version) {
        throw new Error(`expected ${CrateName} version ${version}`)
      }
    } catch (error) {
      throw new Error(`${path}: ${formatError(error)}`, { cause: error })
    }
  }
}

export function releaseSection(version: string, changelog: string): string {
  if (!isReleaseVersion(version)) {
    throw new Error(`unsupported release version: ${version}`)
  }

  const heading = `## ${version}`
  const lines = normalizeNewlines(changelog).split('\n')
  const starts = lines.flatMap((line, index) => (line === heading ? [index] : []))

  if (starts.length !== 1) {
    throw new Error(`CHANGELOG.md must contain exactly one '${heading}' heading`)
  }

  const start = starts[0] + 1
  let end = lines.findIndex((line, index) => index >= start && line.startsWith('## '))
  if (end === -1) {
    end = lines.length
  }

  const body = lines.slice(start, end).join('\n').replace(/^\n+|\n+$/g, '')

  if (body.trim() === '') {
    throw new Error(`changelog section '${heading}' is empty`)
  }

  if (Buffer.byteLength(body, 'utf8') >= MaxNotesBytes) {
    throw new Error('changelog section exceeds the 32 KiB release-notes limit')
  }

  return `${body}\n`
}

function run(command: string, args: string[], cwd: string): void {
  const result = ChildProcess.spawnSync(command, args, { cwd, stdio: 'inherit' })

  if (result.error !== undefined) {
    throw result.error
  }

  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} exited with ${String(result.status ?? result.signal)}`)
  }
}

function output(command: string, args: string[], cwd: string): string {
  return ChildProcess.execFileSync(command, args, {
    cwd,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe']
  })
}

export function git(root: string, ...args: string[]): string {
  return output('git', args, root).trim()
}

function isAncestor(root: string, ancestor: string, descendant: string): boolean {
  const result = ChildProcess.spawnSync('git', ['merge-base', '--is-ancestor', ancestor, descendant], {
    cwd: root,
    stdio: 'ignore'
  })

  if (result.error !== undefined) {
    throw result.error
  }

  return result.status === 0
}

function hasPath(root: string, commit: string, path: string): boolean {
  const result = ChildProcess.spawnSync('git', ['cat-file', '-e', `${commit}:${path}`], { cwd: root, stdio: 'ignore' })

  if (result.error !== undefined) {
    throw result.error
  }

  return result.status === 0
}

// Checks that `revision` and, with `base`, every commit after the merge base
// of `base` and `revision` keep the development version and `publish = false`.
// Commits of the range that predate the contract (they lack `ContractPath`)
// are skipped; `revision` itself must always satisfy it.
export function checkDev(root: string, revision: string, base?: string): void {
  if (!FullShaPattern.test(revision)) {
    throw new Error('development check requires a full commit SHA')
  }

  const head = git(root, 'rev-parse', '--verify', `${revision}^{commit}`)
  const commits = [head]

  if (base !== undefined) {
    if (!FullShaPattern.test(base)) {
      throw new Error('development check requires a full base commit SHA')
    }

    const mergeBase = git(root, 'merge-base', `${base}^{commit}`, head)
    commits.push(...git(root, 'rev-list', `${mergeBase}..${head}`)
      .split('\n')
      .filter(sha => sha !== '' && sha !== head && hasPath(root, sha, ContractPath)))
  }

  for (const commit of commits) {
    try {
      checkMetadata(path => git(root, 'show', `${commit}:${path}`), DevelopmentVersion, false)
    } catch (error) {
      throw new Error(`${commit}: ${formatError(error)}`, { cause: error })
    }
  }
}

// Checks that the checkout is the exact commit of the version's annotated tag
// on `main` in the canonical repository, and returns its release notes.
export function validateRelease(root: string, version: string, revision: string, local: boolean): string {
  if (!isReleaseVersion(version)) {
    throw new Error(`unsupported release version: ${version}`)
  }

  if (!FullShaPattern.test(revision)) {
    throw new Error('release event must identify a full Git object SHA')
  }

  const tag = `refs/tags/${version}`

  if (local) {
    if (!CanonicalOrigins.has(git(root, 'remote', 'get-url', 'origin'))) {
      throw new Error('local staging requires the canonical origin')
    }
  } else if (Process.env.GITHUB_REPOSITORY !== CanonicalRepository || Process.env.GITHUB_REF !== tag) {
    throw new Error('release must run in the canonical repository from the exact tag ref')
  }

  if (git(root, 'cat-file', '-t', tag) !== 'tag') {
    throw new Error(`${version} must be an annotated tag`)
  }

  const commit = git(root, 'rev-parse', '--verify', `${tag}^{commit}`)

  if (git(root, 'rev-parse', 'HEAD') !== commit || git(root, 'rev-parse', '--verify', `${revision}^{commit}`) !== commit) {
    throw new Error('tag commit, checkout, and release event revision differ')
  }

  if (!isAncestor(root, commit, 'refs/remotes/origin/main')) {
    throw new Error('the tagged commit must be on origin/main')
  }

  checkDev(root, commit)
  return releaseSection(version, git(root, 'show', `${commit}:CHANGELOG.md`))
}

function replaceOnce(content: string, pattern: RegExp, replacement: string, label: string): string {
  let count = 0
  const next = content.replace(new RegExp(pattern.source, `${pattern.flags.replace('g', '')}g`), () => {
    count++
    return replacement
  })

  if (count !== 1) {
    throw new Error(`cannot locate ${label}`)
  }

  return next
}

function patchSection(
  content: string,
  select: (section: TomlSection) => boolean,
  patch: (section: string) => string,
  label: string
): string {
  const lines = normalizeNewlines(content).split('\n')
  const matches = tomlSections(content).filter(select)

  if (matches.length !== 1) {
    throw new Error(`cannot locate the ${label}`)
  }

  const { start, end } = matches[0]
  const patched = patch(lines.slice(start, end).join('\n')).split('\n')
  return [...lines.slice(0, start), ...patched, ...lines.slice(end)].join('\n')
}

function isLocalCratePackage(section: TomlSection): boolean {
  const names = keyValues(section, 'name')
  return section.header === '[[package]]' &&
    names.length === 1 &&
    names[0] === `"${CrateName}"` &&
    keyValues(section, 'source').length === 0
}

export function stageManifest(content: string, version: string): string {
  return patchSection(
    content,
    section => section.header === '[package]',
    section => replaceOnce(
      replaceOnce(section, /^version = "0\.0\.0-dev"$/m, `version = "${version}"`, 'the development version'),
      /^publish = false$/m,
      'publish = ["crates-io"]',
      'publish = false'
    ),
    '[package] table'
  )
}

export function stageLockfile(content: string, version: string): string {
  return patchSection(
    content,
    isLocalCratePackage,
    section => replaceOnce(section, /^version = "0\.0\.0-dev"$/m, `version = "${version}"`, 'the development version'),
    `local ${CrateName} package`
  )
}

export function patchMetadata(stage: string, version: string): void {
  const manifest = Path.join(stage, ManifestPath)
  const lockfile = Path.join(stage, LockfilePath)
  Fs.writeFileSync(manifest, stageManifest(Fs.readFileSync(manifest, 'utf8'), version))
  Fs.writeFileSync(lockfile, stageLockfile(Fs.readFileSync(lockfile, 'utf8'), version))
  checkMetadata(path => Fs.readFileSync(Path.join(stage, path), 'utf8'), version, 'crates-io')
}

export function checkStage(stage: string): void {
  const changed = git(stage, 'diff', '--name-only', '--no-renames', 'HEAD', '--').split('\n').filter(path => path !== '').sort()
  const expected = [...MetadataPaths].sort()

  if (
    changed.join('\n') !== expected.join('\n') ||
    git(stage, 'diff', '--cached', '--name-only') !== '' ||
    git(stage, 'ls-files', '--others') !== ''
  ) {
    throw new Error('unexpected changes in the release worktree')
  }
}

function isInside(child: string, parent: string): boolean {
  const relative = Path.relative(parent, child)
  return relative === '' || (!relative.startsWith('..') && !Path.isAbsolute(relative))
}

export function createStage(root: string, stage: string, target: string, version: string): void {
  if (Fs.existsSync(stage) || isInside(stage, root) || isInside(target, root) || isInside(target, stage)) {
    throw new Error('use a fresh stage and an external target directory outside both checkouts')
  }

  run('git', ['worktree', 'add', '--detach', stage, 'HEAD'], root)
  patchMetadata(stage, version)
  checkStage(stage)
}

export function packageCrate(stage: string, target: string, verify: boolean): void {
  const args = [
    'package', '--package', CrateName, '--allow-dirty', '--locked', '--registry', 'crates-io',
    '--target-dir', target
  ]

  if (!verify) {
    args.push('--no-verify')
  }

  run('cargo', args, stage)
}

function archiveMember(archive: string, path: string): string {
  return output('tar', ['--extract', '--gzip', '--to-stdout', '--file', archive, path], Path.dirname(archive))
}

export function verifyArchive(archive: string, stage: string, version: string): string {
  if (Fs.statSync(archive).size > MaxArchiveBytes) {
    throw new Error('crate archive exceeds the crates.io size limit')
  }

  const prefix = `${CrateName}-${version}/`
  const members = output('tar', ['--list', '--gzip', '--file', archive], Path.dirname(archive)).split('\n').filter(path => path !== '')

  if (members.length === 0 || members.some(path => !path.startsWith(prefix) || path.split('/').includes('..'))) {
    throw new Error('crate archive contains a path outside its package directory')
  }

  const manifest = parseManifestPackage(archiveMember(archive, `${prefix}Cargo.toml`))

  if (manifest.name !== CrateName || manifest.version !== version || manifest.publish !== 'crates-io') {
    throw new Error('archive manifest does not identify the staged release')
  }

  if (lockedPackageVersion(archiveMember(archive, `${prefix}Cargo.lock`), CrateName) !== version) {
    throw new Error('archive lockfile does not identify the staged release')
  }

  const vcs: unknown = JSON.parse(archiveMember(archive, `${prefix}.cargo_vcs_info.json`))
  const head = git(stage, 'rev-parse', 'HEAD')

  if (
    typeof vcs !== 'object' || vcs === null ||
    !('git' in vcs) || !('path_in_vcs' in vcs) ||
    JSON.stringify(vcs.git) !== JSON.stringify({ sha1: head, dirty: true }) ||
    vcs.path_in_vcs !== 'source'
  ) {
    throw new Error('archive provenance does not identify the staged checkout')
  }

  return Crypto.createHash('sha256').update(Fs.readFileSync(archive)).digest('hex')
}

// Checks the re-export crate under the former name and returns its version.
// Its manifest keeps a fixed shape: the deprecation notice, the deprecated
// maintenance badge, a workspace of its own, and one dependency on the
// release of the same version.
export function parseDeprecatedManifest(content: string): string {
  const sections = tomlSections(content)
  const allowed = new Set(['', '[package]', '[badges]', '[workspace]', '[dependencies]'])
  const unexpected = sections.find(section => !allowed.has(section.header))

  if (unexpected !== undefined) {
    throw new Error(`${DeprecatedManifestPath}: unexpected ${unexpected.header} table`)
  }

  const { name, version } = packageIdentity(content)
  const packageSection = singleSection(sections, '[package]')
  const description = basicString(singleValue(packageSection, 'description', '[package]'), '[package] description')
  const badges = singleSection(sections, '[badges]')
  const dependencies = singleSection(sections, '[dependencies]').lines
    .filter(line => line.trim() !== '' && !line.trim().startsWith('#'))
  singleSection(sections, '[workspace]')

  if (name !== DeprecatedCrateName || !isReleaseVersion(version)) {
    throw new Error(`${DeprecatedManifestPath}: expected package ${DeprecatedCrateName} with a release version`)
  }

  if (!description.startsWith(`Deprecated: renamed to \`${CrateName}\`.`)) {
    throw new Error(`${DeprecatedManifestPath}: the description must start with the deprecation notice`)
  }

  if (keyValues(packageSection, 'publish').length !== 0) {
    throw new Error(`${DeprecatedManifestPath}: must not restrict publish`)
  }

  if (singleValue(badges, 'maintenance', '[badges]') !== '{ status = "deprecated" }') {
    throw new Error(`${DeprecatedManifestPath}: the maintenance badge must be deprecated`)
  }

  if (dependencies.length !== 1 || dependencies[0] !== `${CrateName} = "${version}"`) {
    throw new Error(`${DeprecatedManifestPath}: must depend only on ${CrateName} = "${version}"`)
  }

  return version
}

export function readDeprecatedVersion(root: string): string {
  return parseDeprecatedManifest(Fs.readFileSync(Path.join(root, DeprecatedManifestPath), 'utf8'))
}

export function verifyDeprecatedArchive(archive: string, root: string, version: string): string {
  if (Fs.statSync(archive).size > MaxArchiveBytes) {
    throw new Error('crate archive exceeds the crates.io size limit')
  }

  const prefix = `${DeprecatedCrateName}-${version}/`
  const members = output('tar', ['--list', '--gzip', '--file', archive], Path.dirname(archive)).split('\n').filter(path => path !== '')
  const expected = ['.cargo_vcs_info.json', 'Cargo.lock', 'Cargo.toml', 'Cargo.toml.orig', 'LICENSE', 'README.md', 'src/lib.rs']

  if (members.map(path => path.slice(prefix.length)).sort().join('\n') !== expected.join('\n') || members.some(path => !path.startsWith(prefix))) {
    throw new Error('deprecated crate archive does not contain exactly the expected files')
  }

  const manifest = packageIdentity(archiveMember(archive, `${prefix}Cargo.toml`))
  if (manifest.name !== DeprecatedCrateName || manifest.version !== version) {
    throw new Error('deprecated crate archive manifest does not identify the release')
  }

  if (parseDeprecatedManifest(archiveMember(archive, `${prefix}Cargo.toml.orig`)) !== version) {
    throw new Error('deprecated crate archive contains another manifest')
  }

  const dependency = lockedPackages(archiveMember(archive, `${prefix}Cargo.lock`), CrateName)
  if (dependency.length !== 1 || dependency[0].version !== version || dependency[0].source !== CratesIoSource) {
    throw new Error(`deprecated crate archive must lock ${CrateName} ${version} from crates.io`)
  }

  const vcs: unknown = JSON.parse(archiveMember(archive, `${prefix}.cargo_vcs_info.json`))
  if (JSON.stringify(vcs) !== JSON.stringify({ git: { sha1: git(root, 'rev-parse', 'HEAD') }, path_in_vcs: DeprecatedCratePath })) {
    throw new Error('deprecated crate archive provenance does not identify the clean release checkout')
  }

  return Crypto.createHash('sha256').update(Fs.readFileSync(archive)).digest('hex')
}

// Packages the re-export crate from the clean tag checkout. `aluminium-dsl-forge`
// of the same version must already be in the crates.io index. The crate's
// ignored `Cargo.lock` is resolved once and written here, so that packaging
// and a following `cargo publish --locked` use the same resolution and the
// same archive bytes; neither step runs a build script.
export function stageDeprecated(root: string, target: string, version: string): string {
  if (readDeprecatedVersion(root) !== version) {
    throw new Error(`${DeprecatedCrateName} is not versioned ${version}`)
  }

  if (isInside(target, root) || Fs.existsSync(Path.join(root, DeprecatedCratePath, 'Cargo.lock'))) {
    throw new Error('use a clean checkout and an external target directory')
  }

  const manifest = Path.join(root, DeprecatedManifestPath)
  run('cargo', ['generate-lockfile', '--manifest-path', manifest], root)
  run('cargo', [
    'package', '--manifest-path', manifest, '--locked', '--no-verify',
    '--registry', 'crates-io', '--target-dir', target
  ], root)

  if (git(root, 'status', '--porcelain') !== '') {
    throw new Error('packaging changed the release checkout')
  }

  return verifyDeprecatedArchive(Path.join(target, 'package', `${DeprecatedCrateName}-${version}.crate`), root, version)
}

export function formatError(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

const usage = `usage:
  release_contract.ts check-dev REVISION [--base REVISION]
  release_contract.ts stage VERSION REVISION --stage-dir DIR --target-dir DIR
    --notes-output FILE --digest-output FILE [--no-verify] [--local]
  release_contract.ts package-check --stage-dir DIR --target-dir DIR --digest-output FILE
  release_contract.ts deprecated-check [VERSION]
  release_contract.ts stage-deprecated VERSION REVISION --target-dir DIR --digest-output FILE [--local]`

function requiredPath(value: string | boolean | undefined, option: string): string {
  if (typeof value !== 'string' || value === '') {
    throw new Error(`${option} is required\n${usage}`)
  }

  return Path.resolve(value)
}

export function main(argv: string[]): number {
  try {
    const { values, positionals } = parseArgs({
      args: argv,
      allowPositionals: true,
      strict: true,
      options: {
        base: { type: 'string' },
        'stage-dir': { type: 'string' },
        'target-dir': { type: 'string' },
        'notes-output': { type: 'string' },
        'digest-output': { type: 'string' },
        'no-verify': { type: 'boolean', default: false },
        local: { type: 'boolean', default: false }
      }
    })
    const [command, ...rest] = positionals

    if (command === 'check-dev' && rest.length === 1) {
      checkDev(RepositoryRoot, rest[0], values.base)
      console.log(`every checked commit keeps ${CrateName} ${DevelopmentVersion} and publish = false`)
      return 0
    }

    if (command === 'stage' && rest.length === 2) {
      const [version, revision] = rest
      const stage = requiredPath(values['stage-dir'], '--stage-dir')
      const target = requiredPath(values['target-dir'], '--target-dir')
      const notesOutput = requiredPath(values['notes-output'], '--notes-output')
      const digestOutput = requiredPath(values['digest-output'], '--digest-output')
      const verify = values['no-verify'] !== true
      const notes = validateRelease(RepositoryRoot, version, revision, values.local === true)
      createStage(RepositoryRoot, stage, target, version)
      packageCrate(stage, target, verify)

      if (verify) {
        run('cargo', ['test', '--locked', '--all-features', '--target-dir', target], stage)
      }

      checkStage(stage)
      const digest = verifyArchive(Path.join(target, 'package', `${CrateName}-${version}.crate`), stage, version)
      Fs.writeFileSync(notesOutput, notes)
      Fs.writeFileSync(digestOutput, `${digest}\n`)
      console.log(digest)
      return 0
    }

    if (command === 'package-check' && rest.length === 0) {
      const stage = requiredPath(values['stage-dir'], '--stage-dir')
      const target = requiredPath(values['target-dir'], '--target-dir')
      const digestOutput = requiredPath(values['digest-output'], '--digest-output')
      checkDev(RepositoryRoot, git(RepositoryRoot, 'rev-parse', 'HEAD'))
      createStage(RepositoryRoot, stage, target, PackageCheckVersion)
      packageCrate(stage, target, true)
      checkStage(stage)
      const digest = verifyArchive(Path.join(target, 'package', `${CrateName}-${PackageCheckVersion}.crate`), stage, PackageCheckVersion)
      Fs.writeFileSync(digestOutput, `${digest}\n`)
      console.log(digest)
      return 0
    }

    if (command === 'deprecated-check' && rest.length <= 1) {
      const deprecated = readDeprecatedVersion(RepositoryRoot)

      if (rest.length === 0) {
        console.log(`${DeprecatedCrateName} ${deprecated}`)
        return 0
      }

      if (!isReleaseVersion(rest[0])) {
        throw new Error(`unsupported release version: ${rest[0]}`)
      }

      console.log(`deprecated=${String(rest[0] === deprecated)}`)
      return 0
    }

    if (command === 'stage-deprecated' && rest.length === 2) {
      const [version, revision] = rest
      const target = requiredPath(values['target-dir'], '--target-dir')
      const digestOutput = requiredPath(values['digest-output'], '--digest-output')
      validateRelease(RepositoryRoot, version, revision, values.local === true)
      const digest = stageDeprecated(RepositoryRoot, target, version)
      Fs.writeFileSync(digestOutput, `${digest}\n`)
      console.log(digest)
      return 0
    }

    console.error(usage)
    return 2
  } catch (error) {
    console.error(formatError(error))
    return 1
  }
}

if (Process.argv[1] !== undefined && import.meta.url === pathToFileURL(Process.argv[1]).href) {
  Process.exitCode = main(Process.argv.slice(2))
}
