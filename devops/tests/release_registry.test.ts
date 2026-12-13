import * as Assert from 'node:assert/strict'
import test from 'node:test'
import { findVersion, indexUrl, needsPublish, parseIndex } from '../sources/release_registry.js'

const Digest = 'a'.repeat(64)
const OtherDigest = 'b'.repeat(64)

function entry(vers: string, cksum = Digest, yanked = false): string {
  return JSON.stringify({ name: 'aluminium-dsl-forge', vers, deps: [], cksum, features: {}, yanked })
}

test('builds the sparse index URL of an allowed crate only', () => {
  Assert.equal(indexUrl('aluminium-dsl-forge'), 'https://index.crates.io/al/um/aluminium-dsl-forge')
  Assert.equal(indexUrl('online-dsl-forge'), 'https://index.crates.io/on/li/online-dsl-forge')
  Assert.throws(() => indexUrl('serde'), /unexpected crate name/)
  Assert.throws(() => indexUrl('../aluminium-dsl-forge'), /unexpected crate name/)
})

test('parses index entries strictly', () => {
  const entries = parseIndex('aluminium-dsl-forge', `${entry('0.4.0')}\n${entry('0.4.1', OtherDigest, true)}\n`)
  Assert.deepEqual(entries.map(item => [item.vers, item.yanked]), [['0.4.0', false], ['0.4.1', true]])
  Assert.throws(() => parseIndex('aluminium-dsl-forge', entry('0.4.0', 'A'.repeat(64))), /invalid entry/)
  Assert.throws(() => parseIndex('aluminium-dsl-forge', entry('0.4.0').replace('"yanked":false', '"yanked":"no"')), /invalid entry/)
  Assert.throws(() => parseIndex('aluminium-dsl-forge', entry('0.4.0').replace('aluminium-dsl-forge', 'other')), /invalid entry/)
  Assert.throws(() => parseIndex('aluminium-dsl-forge', '{'), SyntaxError)
})

test('publishes only a missing version and refuses a conflicting one', () => {
  const entries = parseIndex('aluminium-dsl-forge', [entry('0.4.0'), entry('0.4.1', OtherDigest), entry('0.4.2', Digest, true)].join('\n'))
  Assert.equal(needsPublish(findVersion(entries, '0.5.0'), Digest), true)
  Assert.equal(needsPublish(findVersion(entries, '0.4.0'), Digest), false)
  Assert.throws(() => needsPublish(findVersion(entries, '0.4.1'), Digest), /another archive checksum/)
  Assert.throws(() => needsPublish(findVersion(entries, '0.4.2'), Digest), /yanked/)
  Assert.throws(() => findVersion([...entries, ...entries], '0.4.0'), /several entries/)
})
