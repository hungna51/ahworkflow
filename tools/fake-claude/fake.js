// A stand-in for the Claude Code CLI, for screenshots of the assistant panel. No model, no network.
// Debug build of the app only:
//   $env:AHW_FAKE_CLAUDE = "<repo>\tools\fake-claude\claude.cmd"
//
// Protocol: one JSON object per line on stdin and stdout.
//   in   {"type":"control_request","request_id","request":{"subtype":"initialize"|"interrupt"}}
//   out  {"type":"control_response","response":{"subtype":"success","request_id"}}
//   in   {"type":"user","message":{"role":"user","content":[{"type":"text","text"}]}}
//   out  {"type":"system","subtype":"init","session_id","slash_commands":[...]}
//        {"type":"assistant","message":{"content":[{"type":"text"}|{"type":"tool_use","id","name","input"}]}}
//        {"type":"user","message":{"content":[{"type":"tool_result","tool_use_id","content","is_error"}]}}
//        {"type":"control_request","request_id","request":{"subtype":"hook_callback"|"can_use_tool"|"mcp_message",...}}
//          (the app answers each with a "control_response")
//        {"type":"rate_limit_event","rate_limit_info":{"status","utilization","resetsAt"}}
//        {"type":"result","session_id","is_error","result","total_cost_usd","usage":{...}}
//
// Words in the message choose what happens:
//   sua      reads and edits ve_tam.py in the session folder (tool lines and a diff)
//   lenh     asks to run a delete command (permission card of Claude Code)
//   xoa NAME calls AHW's delete_workflow on NAME (AHW's permission card)
//   hoi      shows a question card
//   hanmuc   reports the rate limit
//   5phut    reports a five minute cache, so the chat turns cold five minutes later
const fs = require('fs');
const readline = require('readline');

const args = process.argv.slice(2);
if (args.includes('--version')) {
  console.log('2.1.337 (Claude Code)');
  process.exit(0);
}

const out = (v) => process.stdout.write(JSON.stringify(v) + '\n');
const waiting = new Map();
const session = args[args.indexOf('--resume') + 1] && args.includes('--resume')
  ? args[args.indexOf('--resume') + 1]
  : 'fake-' + Date.now();
let next = 0;

function ask(request) {
  const request_id = 'r' + ++next;
  out({ type: 'control_request', request_id, request });
  return new Promise((done) => waiting.set(request_id, done));
}
const say = (text) => out({ type: 'assistant', parent_tool_use_id: null, message: { content: [{ type: 'text', text }] } });
const use = (id, name, input) => out({ type: 'assistant', parent_tool_use_id: null, message: { content: [{ type: 'tool_use', id, name, input }] } });
const done = (id, content, is_error = false) =>
  out({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content, is_error }] } });
const hook = (id, tool_name, tool_input) =>
  ask({ subtype: 'hook_callback', callback_id: 'h0', tool_use_id: id, input: { tool_name, tool_input, tool_use_id: id } });

async function turn(text) {
  out({ type: 'system', subtype: 'init', session_id: session, slash_commands: ['compact', 'grilling', 'ohta-doc', 'ohta-ve'] });
  const id = () => 't' + Date.now() + '-' + ++next;
  if (/\bsua\b/.test(text)) {
    if (!fs.existsSync('ve_tam.py')) fs.writeFileSync('ve_tam.py', 'ten = tam["ten"]\nghi_chu(msp, ten)\n');
    const read = id();
    use(read, 'Read', { file_path: 've_tam.py' });
    await hook(read, 'Read', { file_path: 've_tam.py' });
    done(read, fs.readFileSync('ve_tam.py', 'utf8'));
    const edit = id();
    const input = { file_path: 've_tam.py', old_string: 'ghi_chu(msp, ten)', new_string: 'day = tam["day"]\nghi_chu(msp, f"{ten} t{day}")' };
    use(edit, 'Edit', input);
    await hook(edit, 'Edit', input);
    done(edit, 'ok');
  }
  if (/\blenh\b/.test(text)) {
    const call = id();
    const input = { command: 'rm -r build' };
    use(call, 'Bash', input);
    await hook(call, 'Bash', input);
    const answer = await ask({ subtype: 'can_use_tool', tool_name: 'Bash', input, tool_use_id: call });
    done(call, answer.behavior === 'allow' ? 'ok' : 'denied', answer.behavior !== 'allow');
  }
  const gone = /\bxoa (\S+)/.exec(text);
  if (gone) {
    await ask({
      subtype: 'mcp_message', server_name: 'ahw',
      message: { jsonrpc: '2.0', id: ++next, method: 'tools/call', params: { name: 'delete_workflow', arguments: { workflow: gone[1] } } },
    });
  }
  if (/\bhoi\b/.test(text)) {
    const input = { questions: [{ header: 'Vị trí', question: 'Khối Kiểm DXF đứng ở đâu?', multiSelect: false,
      options: [{ label: 'Sau Vẽ DXF', description: 'Kiểm ngay khi vẽ xong.' }, { label: 'Sau Xuất CSV', description: 'Kiểm cả hình lẫn số.' }] }] };
    await ask({ subtype: 'can_use_tool', tool_name: 'AskUserQuestion', input, tool_use_id: id() });
  }
  if (/\bhanmuc\b/.test(text)) {
    out({ type: 'rate_limit_event', rate_limit_info: { status: 'allowed_warning', utilization: 0.98, resetsAt: Math.floor(Date.now() / 1000) + 3600 } });
  }
  say('Xong. Đây là trả lời giả của Claude Code.');
  const short = /\b5phut\b/.test(text);
  out({
    type: 'result', session_id: session, is_error: false, result: '', num_turns: 1, total_cost_usd: 0.42,
    usage: { input_tokens: 60000, output_tokens: 1300, cache_read_input_tokens: 0,
      cache_creation: short ? { ephemeral_5m_input_tokens: 100 } : { ephemeral_1h_input_tokens: 100 } },
  });
}

readline.createInterface({ input: process.stdin }).on('line', (line) => {
  let v;
  try { v = JSON.parse(line); } catch { return; }
  if (v.type === 'control_response') {
    const resolve = waiting.get(v.response.request_id);
    if (resolve) resolve(v.response.response || {});
  } else if (v.type === 'control_request') {
    out({ type: 'control_response', response: { subtype: 'success', request_id: v.request_id } });
    if (v.request.subtype === 'interrupt') process.exit(0);
  } else if (v.type === 'user') {
    turn(v.message.content.filter((c) => c.type === 'text').map((c) => c.text).pop() || '');
  }
}).on('close', () => process.exit(0));
