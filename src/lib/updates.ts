export interface Commit {
  commit: { message: string }
}

export function chineseCommitNotes(commits: Commit[]): string[] {
  return commits.flatMap(({ commit }) => {
    const subject = commit.message.split(/\r?\n/, 1)[0]
    const note = subject.match(/\p{Script=Han}+/gu)?.join('') ?? ''
    return note ? [note] : []
  })
}

export async function fetchChineseCommitNotes(currentVersion: string, nextVersion: string): Promise<string[]> {
  const notes: string[] = []
  let page = 1
  let totalCommits: number
  do {
    const response = await fetch(`https://api.github.com/repos/Darkerhao/marklite-desktop/compare/v${currentVersion}...v${nextVersion}?per_page=100&page=${page}`, {
      headers: { Accept: 'application/vnd.github+json' },
      signal: AbortSignal.timeout(15000),
      cache: 'no-store',
    })
    if (!response.ok) throw new Error(`更新说明加载失败（${response.status}）。`)
    const data = await response.json() as { commits: Commit[]; total_commits: number }
    notes.push(...chineseCommitNotes(data.commits))
    totalCommits = data.total_commits
  } while (page++ * 100 < totalCommits)
  return notes
}
