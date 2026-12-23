// A stand-in for the Teams plugin: one made-up order, and sends that only land in state.json
// beside this file. No network. For trying the AI tab (debug build, with tools/fake-claude):
//   cargo build -p ahw-app            # first: cargo itself needs the real USERPROFILE
//   $t = "D:\dev\ahw-test"            # any test folder
//   New-Item -ItemType Directory -Force "$t\AHWorkflow\plugins", "$t\.claude\skills\ohta-lamdon"
//   # An old copy must go first, or the new one is put inside it and the old one stays.
//   Remove-Item -Recurse -Force "$t\AHWorkflow\plugins\fake-teams" -ErrorAction SilentlyContinue
//   Copy-Item -Recurse tools\fake-teams "$t\AHWorkflow\plugins\fake-teams"
//   Set-Content "$t\.claude\skills\ohta-lamdon\SKILL.md" "fake"
//   $env:AHW_FAKE_CLAUDE = (Resolve-Path tools\fake-claude\claude.cmd).Path
//   $env:USERPROFILE = $t
//   & "$env:CARGO_TARGET_DIR\debug\ahw-app.exe"
// Then open the tab "Đơn thử", click the row AB-7, pick "AI" and press "Làm đơn".
const fs = require('fs');
const path = require('path');

const file = path.join(__dirname, 'state.json');
const state = () => {
  try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return { tin: [], cot: { trang_thai: 'Đang triển khai' } }; }
};
const save = (s) => fs.writeFileSync(file, JSON.stringify(s, null, 2));
const print = (v) => process.stdout.write(JSON.stringify(v));

// The local time, as the plugin writes `luc`.
const now = () => {
  const d = new Date();
  return new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19);
};

const CHECKER = 'Người Kiểm (giả)';
const ORDER = { id: '7', ma: 'AB-7', do_kho: '2', nguoi_check: CHECKER };

function tool(name, args) {
  const s = state();
  switch (name) {
    case 'doc-don':
      return { ...ORDER, trang_thai: s.cot.trang_thai };
    case 'doc-chuoi':
      return { tin: s.tin };
    case 'gui-tin':
      s.tin.push({ id: 'm' + s.tin.length, nguoi: 'AI (giả)', luc: now(), noi_dung: args.noi_dung || '', tep: args.tep || [] });
      save(s);
      return { chuoi: 'c1', tao_chuoi_moi: false };
    case 'sua-don':
      Object.assign(s.cot, args.sua);
      save(s);
      return {};
    case 'dinh-tep':
      return {};
    case 'tai-tep': {
      const out = path.join(__dirname, 'khach.txt');
      fs.writeFileSync(out, 'Bản vẽ giả của đơn AB-7.\n');
      return { tep: [out] };
    }
    default:
      return null;
  }
}

function orderWindow(lenh) {
  const s = state();
  const field = (n, label, value) => ({ name: n, label, kind: 'text', editable: false, required: false, value });
  switch (lenh) {
    case 'doc':
      return {
        lenh, don: { id: ORDER.id, ma: ORDER.ma },
        form: { groups: [{ title: '', fields: [field('TT', 'Trạng thái', s.cot.trang_thai), field('DK', 'Độ khó', ORDER.do_kho), field('NC', 'Người check', CHECKER)] }] },
        tab: [{ ten: 'ai', nhan: 'AI', khung: 'job', sau: 'chat', ma_don: ORDER.ma }],
        cot: [], quyen: { sua: false, loi: null },
      };
    case 'tep-ds':
      return { lenh, tep: [] };
    case 'chat-doc':
      return {
        lenh, toi: { id: 'ai', ten: 'AI (giả)' }, bo_cam_xuc: [],
        chuoi: [{ id: 'c1', kenh: 'k', cot: 'x', tin: s.tin.map((t) => ({ ...t, la_toi: true, goc_id: 'c1', tep: [], anh: [], the: [], nhac: [], cam_xuc: [] })) }],
      };
    case 'chat-thanh-vien':
      return { lenh, thanh_vien: [{ ten: CHECKER, email: 'kiem@example.com', id: 'k' }] };
    default:
      return null;
  }
}

const table = () => ({
  view: 'bang_don', nguon: 'Đơn thử', nguon_ds: [{ ten: 'Đơn thử' }],
  cot: [{ ten: 'Title', ten_hien: 'Mã', kieu: 'text' }, { ten: 'TT', ten_hien: 'Trạng thái', kieu: 'text' }],
  columns: ['Mã', 'Trạng thái'],
  dong: [{ id: ORDER.id, cells: [ORDER.ma, state().cot.trang_thai] }],
});

let input = '';
process.stdin.on('data', (d) => (input += d));
process.stdin.on('end', () => {
  const [mode, a, b] = process.argv.slice(2);
  let args = {};
  try { args = JSON.parse(input || '{}'); } catch { /* the Orders tab may send nothing */ }
  if (mode === 'tool') {
    const result = tool(a, args);
    if (result) return print({ result });
    print({ error: `Không có hành động \`${a}\`` });
    process.exit(1);
  }
  if (a === 'don') return print(table());
  if (a === 'tai-khoan') return print({ tai_khoan: 'AI', mot_lan: true });
  if (a === 'cua-so-don') {
    const out = orderWindow(b);
    if (out) return print(out);
  }
  process.stderr.write('Plugin giả không có lệnh này.');
  process.exit(1);
});
