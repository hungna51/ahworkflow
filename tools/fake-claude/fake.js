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
//   goi NAME JSON  calls the AHW tool NAME with JSON (the rest of the message) and says its answer
//   hoi      shows a question card
//   hinh     calls AHW's ask_user with pictures (writes mau-tam.png and mau-tam.pdf, made up
//            here, into the session folder) and replies with Markdown
//   hanmuc   reports the rate limit
//   5phut    reports a five minute cache, so the chat turns cold five minutes later
//   lamdon   the session of an order (what "Làm đơn" sends): reads the order and its thread,
//            asks a question with pictures, then asks to send a check (see tools/fake-teams)
//   loayhoay an order session that tries the same step again and again and never ends (G32)
//   (a goal with bang-gia.csv, G31)  says it is done at once, leaves an empty file at turn 2 and a
//            filled one at turn 3
//   hethanmuc  the first time in a folder: refused for the usage limit, which opens in 90 s
// In the chat "Điều phối" (known by its system note): every message reads the status of the
// orders; one with "giao" or "làm giúp" also hands order 7 of the fake Teams over to its session.
const fs = require('fs');
const path = require('path');
const readline = require('readline');
const zlib = require('zlib');

const args = process.argv.slice(2);
if (args.includes('--version')) {
  console.log('2.1.337 (Claude Code)');
  process.exit(0);
}

// One question without tools (`--output-format json`, the prompt on stdin): the lessons of a corrected
// order, the watchdog of a long turn, or the judge of a goal. What it says is made up from the words of the prompt.
if (args[args.indexOf('--output-format') + 1] === 'json') {
  const prompt = fs.readFileSync(0, 'utf8');
  const quote = /"noi_dung":"([^"]*tháng trước[^"]*)"/.exec(prompt)?.[1] ?? '';
  const lesson = { cau: 'Ô trống điền số của tháng trước, không điền số 0.', noi: 'skill', ten: 'bao-cao',
    cu: '1. Ô trống điền số 0.', moi: '1. Ô trống điền số của tháng trước, vì số 0 làm lệch trung bình.',
    bang_chung: [{ trich: quote }] };
  const answer = prompt.includes('rút kinh nghiệm') ? { bai_hoc: quote ? [lesson] : [], ly_do: quote ? '' : 'không ai nói phải làm thế nào' }
    : prompt.includes('Bạn canh') ? { van_de: (prompt.match(/Thử bước 2 lần \d+: chưa đạt\./g) ?? []).slice(-1)
      .map((trich) => ({ loai: 'lap_lai', cau: `AI chạy lại bước 2, tới ${/lần \d+/.exec(trich)[0]} vẫn chưa đạt.`, trich })) }
    : prompt.includes('Bạn chấm') ? { dat: false, thieu: ['chưa thấy số liệu'], bang_chung: '' } : {};
  console.log(JSON.stringify({ type: 'result', is_error: false, result: JSON.stringify(answer), total_cost_usd: 0.02,
    usage: { input_tokens: 9000, output_tokens: 300 } }));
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

/** A plate with two holes, the left one ringed: a sample picture. */
function samplePng() {
  const [w, h] = [480, 240];
  const rows = Buffer.alloc((w * 3 + 1) * h, 255);
  const ring = (x, y, cx, cy, r) => Math.abs(Math.hypot(x - cx, y - cy) - r) < 2.5;
  for (let y = 0; y < h; y++) {
    rows[y * (w * 3 + 1)] = 0;
    for (let x = 0; x < w; x++) {
      const edge = (x > 30 && x < 450 && (Math.abs(y - 40) < 2 || Math.abs(y - 200) < 2)) ||
        (y > 40 && y < 200 && (Math.abs(x - 30) < 2 || Math.abs(x - 450) < 2));
      const hole = ring(x, y, 130, 120, 24) || ring(x, y, 350, 120, 24);
      if (edge || hole) rows.set([30, 30, 30], y * (w * 3 + 1) + 1 + x * 3);
    }
  }
  const crc = (buf) => {
    let c = ~0;
    for (const b of buf) {
      c ^= b;
      for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
    return ~c >>> 0;
  };
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([0x89, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}

/** A one page PDF: a frame and two squares. */
function samplePdf() {
  const stream = '2 w 10 10 380 180 re S 40 60 60 60 re S 0.8 0 0 RG 290 60 60 60 re S';
  const objects = ['<< /Type /Catalog /Pages 2 0 R >>', '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R >>',
    `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`];
  let out = '%PDF-1.4\n';
  const at = objects.map((o, i) => {
    const from = out.length;
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
    return from;
  });
  const xref = out.length;
  out += 'xref\n0 5\n0000000000 65535 f \n' + at.map((a) => String(a).padStart(10, '0') + ' 00000 n \n').join('');
  return out + `trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
}

const drawing = (body) => `<svg viewBox="0 0 112 75" xmlns="http://www.w3.org/2000/svg"><rect x="6" y="8" width="100" height="59" fill="none" stroke="#222" stroke-width="2"/>${body}</svg>`;

function pictureQuestions() {
  fs.writeFileSync('mau-tam.png', samplePng());
  fs.writeFileSync('mau-tam.pdf', samplePdf());
  // Absolute, so a resumed session in another folder finds them too.
  const png = path.resolve('mau-tam.png');
  const pdf = path.resolve('mau-tam.pdf');
  const hole = (r) => `<circle cx="34" cy="37" r="${r}" fill="none" stroke="#c22" stroke-width="3"/>`;
  return { questions: [
    { title: 'Lỗ', question: 'Lỗ được khoanh đỏ nên là loại nào?', image: { path: png, mark: [[0.19, 0.34, 0.16, 0.32]], alt: 'Tấm mẫu có hai lỗ, lỗ trái được khoanh đỏ' },
      options: [
        { label: 'Lỗ tròn', description: 'Đường kính 12.', image: { svg: drawing(hole(10)), alt: 'Lỗ tròn ở bên trái' } },
        { label: 'Lỗ ô van', description: 'Dài 20, rộng 12.', image: { svg: drawing('<rect x="20" y="29" width="30" height="16" rx="8" fill="none" stroke="#c22" stroke-width="3"/>'), alt: 'Lỗ ô van ở bên trái' } },
        { label: 'Hình hỏng', description: 'Tệp không có, để thử dòng báo lỗi.', image: { path: 'khong-co.png', alt: 'Hình không tồn tại' } },
      ] },
    { title: 'Ô vuông', question: 'Ô vuông bên phải trên bản mẫu có đúng chỗ không?',
      image: { path: pdf, page: 1, crop: [0.5, 0, 0.5, 1], alt: 'Nửa phải của trang mẫu, có một ô vuông đỏ' },
      options: [{ label: 'Đúng' }, { label: 'Sai' }] },
    { title: 'Đế', question: 'Đế này đặt đúng chiều chưa?',
      image: { svg: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1200 800'><rect x='100' y='100' width='1000' height='600' fill='none' stroke='#222' stroke-width='12'/><circle cx='320' cy='400' r='90' fill='none' stroke='#c22' stroke-width='16'/></svg>", alt: 'Đế có một lỗ đỏ bên trái' },
      options: [{ label: 'Đúng' }, { label: 'Ngược' }] },
    { title: 'Tên', question: 'Đặt tên tấm mẫu là gì?', options: [{ label: 'tam-mau' }, { label: 'tam-thu' }] },
  ] };
}

const coordinator = args.join(' ').includes('Điều phối');
const MARKDOWN = '## Kết quả\n\nĐã xem **hai lỗ** của `mau_tam`, *chưa sửa gì*.\n\n- lỗ trái\n- lỗ phải\n\n1. đo\n2. ghi\n\n```python\nten = tam["ten"]\n```\n\n[Trang web](https://example.com) <b>thẻ HTML hiện thành chữ</b>';

/** One call of a tool of AHW; resolves with what it answered. */
const ahw = async (name, args) => {
  const answer = await ask({
    subtype: 'mcp_message', server_name: 'ahw',
    message: { jsonrpc: '2.0', id: ++next, method: 'tools/call', params: { name, arguments: args } },
  });
  return answer.mcp_response?.result?.content?.[0]?.text ?? '';
};

async function orderTurn() {
  say('Đọc đơn và chuỗi trao đổi.');
  await ahw('doc_don', {});
  await ahw('doc_chuoi', {});
  const answer = await ahw('ask_user', { questions: [pictureQuestions().questions[0]] });
  fs.writeFileSync('ban-ve.txt', 'Bản vẽ giả.\n');
  const sent = await ahw('gui_check', { noi_dung: 'Nhờ check đơn này, đơn này là đơn test.', tep: ['ban-ve.txt'] });
  say(`Đã nhận trả lời: ${answer}\n\n${sent}`);
}

async function coordinatorTurn(text) {
  const status = await ahw('tinh_trang', {});
  let handed = '';
  if (/giao|làm giúp/i.test(text)) {
    handed = await ahw('mo_phien', { nguon: 'Đơn thử', don: '7', tin: 'Làm đơn này.' });
  }
  say(`Tình trạng: ${status}\n\n${handed}`);
}

async function turn(text) {
  out({ type: 'system', subtype: 'init', session_id: session, slash_commands: ['compact', 'grilling', 'ohta-doc', 'ohta-ve'] });
  if (coordinator) {
    await coordinatorTurn(text);
    return out({ type: 'result', session_id: session, is_error: false, result: '', total_cost_usd: 0.01,
      usage: { input_tokens: 100, output_tokens: 20, cache_creation: { ephemeral_1h_input_tokens: 10 } } });
  }
  if (/\bhethanmuc\b/.test(text) && !fs.existsSync('het-han-muc')) {
    fs.writeFileSync('het-han-muc', '');
    out({ type: 'rate_limit_event', rate_limit_info: { status: 'rejected', resetsAt: Math.floor(Date.now() / 1000) + 90 } });
    return out({ type: 'result', session_id: session, is_error: true, result: 'usage limit reached' });
  }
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
  const call = /\bgoi (\w+) (\{.*\})/s.exec(text);
  if (call) say(await ahw(call[1], JSON.parse(call[2])));
  const goal = /\[Mục tiêu, lượt (\d+)\/[^]*bang-gia\.csv/.exec(text);
  if (goal) {
    await new Promise((r) => setTimeout(r, 4000));
    if (+goal[1] > 1) fs.writeFileSync('bang-gia.csv', +goal[1] > 2 ? 'a;1\n' : '');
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
  if (/\bloayhoay\b/.test(text)) {
    for (let n = 1; ; n++) {
      say(`Thử bước 2 lần ${n}: chưa đạt.`);
      await new Promise((next) => setTimeout(next, 5000));
    }
  }
  if (/\blamdon\b/.test(text)) {
    await orderTurn();
  } else if (/\bhinh\b/.test(text)) {
    await ask({
      subtype: 'mcp_message', server_name: 'ahw',
      message: { jsonrpc: '2.0', id: ++next, method: 'tools/call', params: { name: 'ask_user', arguments: pictureQuestions() } },
    });
    say(`${MARKDOWN}\n\n[Mở tệp mẫu](file:///${path.resolve('mau-tam.pdf').replace(/\\/g, '/')})`);
  } else {
    say('Xong. Đây là trả lời giả của Claude Code.');
  }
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
