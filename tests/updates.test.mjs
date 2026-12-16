import assert from 'node:assert/strict'
import { test } from 'node:test'
import { chineseCommitNotes, fetchChineseCommitNotes } from '../src/lib/updates.ts'

test('shows only the Chinese part of commit subjects without English, hashes or body text', () => {
  assert.deepEqual(chineseCommitNotes([
    { commit: { message: 'feat(reader): 新增最近阅读列表\n\n补充细节不应展示' } },
    { commit: { message: 'fix: 修复窗口拖动问题 (#123)' } },
    { commit: { message: 'chore: bump version 0.1.7' } },
    { commit: { message: 'feat: 新增 Markdown 导出功能' } },
  ]), ['新增最近阅读列表', '修复窗口拖动问题', '新增导出功能'])
})

test('reads all changes between the installed and offered release', async (context) => {
  context.mock.method(globalThis, 'fetch', async (url, options) => {
    assert.equal(url, 'https://api.github.com/repos/Darkerhao/marklite-desktop/compare/v0.1.5...v0.1.8?per_page=100&page=1')
    assert.equal(options.cache, 'no-store')
    assert.ok(options.signal instanceof AbortSignal)
    return Response.json({ total_commits: 1, commits: [{ commit: { message: 'fix: 修复阅读进度' } }] })
  })
  assert.deepEqual(await fetchChineseCommitNotes('0.1.5', '0.1.8'), ['修复阅读进度'])
})

test('keeps changes from later pages when a user skips many releases', async (context) => {
  context.mock.method(globalThis, 'fetch', async (url) => Response.json({
    total_commits: 101,
    commits: url.endsWith('page=1')
      ? Array.from({ length: 100 }, () => ({ commit: { message: 'chore: internal cleanup' } }))
      : [{ commit: { message: 'fix: 修复最近阅读列表' } }],
  }))
  assert.deepEqual(await fetchChineseCommitNotes('0.1.0', '0.1.8'), ['修复最近阅读列表'])
})

test('reports note failures so the dialog can distinguish them from empty Chinese notes', async (context) => {
  const request = context.mock.method(globalThis, 'fetch', async () => new Response(null, { status: 403 }))
  await assert.rejects(fetchChineseCommitNotes('0.1.5', '0.1.8'), /403/)
  request.mock.mockImplementation(async () => { throw new TypeError('Failed to fetch') })
  await assert.rejects(fetchChineseCommitNotes('0.1.5', '0.1.8'), /Failed to fetch/)
})
