import type { ScanResult } from '../types/git'
import { command } from './command'

export function scanGitCommits(reportDate: string): Promise<ScanResult> {
  return command('scan_git_commits', { reportDate })
}
