export default {
  title: 'Agents',
  navLabel: 'Agents',
  intro:
    'A coding agent such as Claude Code or Codex can look after your games for you: add and remove games, change a cartridge picture, and back up, restore or clear saves and save states. It talks to this device the same way this page does, over your Wi-Fi.',
  howTitle: 'How it works',
  how1: 'Keep Gamebit open on the device (MCP → Gamebit). The agent can only reach it while it is open.',
  how2: 'Copy the prompt below and paste it into your agent on a computer on the same network.',
  how3: 'When the agent asks, give it the 4-digit PIN shown on the device. The PIN changes every time Gamebit starts.',
  notMcp:
    'This is a plain HTTP API, not an MCP server: the agent uses curl or similar, no setup needed.',
  copyPrompt: 'Copy prompt',
  copied: 'Prompt copied',
  copyFailed: 'Could not copy. Select the text below and copy it.',
  showPrompt: 'Show the prompt',
  baseUrl: 'Base URL',
  authTitle: 'Authentication',
  auth1:
    'Every request under /api needs HTTP Basic authentication: user "slot", password the PIN on the device. GET /api/auth is the only exception.',
  auth2: 'There are no cookies or session tokens. The header is sent on every request, so curl -u works as is.',
  auth3: 'A wrong or old PIN gets 401. Stopping Gamebit stops the server, so nothing answers until it is opened again, with a new PIN.',
  referenceTitle: 'API reference',
  referenceNote:
    'Read from the device\'s server code. There is no self-describing endpoint, so this list is the description.',
  colEndpoint: 'Endpoint',
  params: 'Params',
  body: 'Body',
  returns: 'Returns',
  unclearTitle: 'Things to know',
  unclear1: 'Game ids are positions in a sorted list and change when games are added, removed or renamed.',
  unclear2: 'The server does not check ROM upload extensions. Wrong files just never show up as games.',
  unclear3: 'Uploads replace files of the same name without asking. Back up saves first.',
  unclear4: 'The art server behind fetch-label needs the device to reach the internet; it answers 502 when it cannot.',
}
