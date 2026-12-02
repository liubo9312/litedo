// 快速录音（E-11）：MediaRecorder 录音存到数据目录 recordings/ 下，文件名带时间戳。
// 不自动转写、不上传；保存失败会抛错给调用方提示。
import { api } from './api'

export async function recordingsDir(): Promise<string> {
  const dir = await api.data.dir()
  return dir.replace(/[\\/]+$/, '') + '/recordings'
}

export async function saveRecording(blob: Blob): Promise<{ name: string; path: string }> {
  const dir = await recordingsDir()
  const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs')
  await mkdir(dir, { recursive: true }).catch(() => {})
  const stamp = new Date()
    .toLocaleString('sv-SE', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' })
    .replace(/[^0-9]/g, '')
  const name = `录音-${stamp}.webm`
  const buf = new Uint8Array(await blob.arrayBuffer())
  await writeFile(dir + '/' + name, buf)
  return { name, path: dir + '/' + name }
}
