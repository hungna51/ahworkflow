// Plugin mẫu "Tab mẫu": lệnh của một tab dùng đủ phần mới của G8. Không gọi mạng, không ghi tệp.
//
// Cách gọi: node tab_mau.mjs tab | chi-tiet | gui <mã đơn>
// Ứng dụng đưa dữ liệu qua stdin dạng JSON:
//   {}                      lệnh của tab, hoặc nút không có ô nhập
//   {"inputs": {...}}       nút có ô nhập: tên ô và chữ người dùng nhập
//   {"row": "<id>"}         người dùng bấm một dòng của bảng
// Lệnh in ra stdout một màn hình dạng JSON. Mô tả đầy đủ: plugins-mau/README.md.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ME = ['node', 'tab_mau.mjs'];
const ORDERS = [
  { ma: 'A-1001', khach: 'Công ty Alpha', trang_thai: 'Mới' },
  { ma: 'A-1002', khach: 'Công ty Beta', trang_thai: 'Đang làm' },
  { ma: 'A-1003', khach: 'Công ty Gamma', trang_thai: 'Chờ duyệt' },
  { ma: 'A-1004', khach: 'Công ty Delta', trang_thai: 'Xong' },
];
const STATUSES = [...new Set(ORDERS.map((o) => o.trang_thai))];

function stdin() {
  try {
    return JSON.parse(readFileSync(0, 'utf8') || '{}');
  } catch {
    return {};
  }
}

// Màn hình đầu: bảng đơn bấm được từng dòng, và nút "Tìm" có ba ô nhập.
function tab(inputs = {}) {
  const tu = (inputs.tu ?? '').trim().toLowerCase();
  const rows = ORDERS.filter(
    (o) =>
      (!tu || o.ma.toLowerCase().includes(tu) || o.khach.toLowerCase().includes(tu)) &&
      (!inputs.trang_thai || o.trang_thai === inputs.trang_thai),
  );
  return {
    view: 'table',
    columns: ['Mã đơn', 'Khách', 'Trạng thái'],
    // Dòng có `id` thì bấm được; `id` là thứ lệnh của `row_action` nhận lại.
    rows: rows.map((o) => ({ id: o.ma, cells: [o.ma, o.khach, o.trang_thai] })),
    row_action: { command: [...ME, 'chi-tiet'] },
    actions: [
      {
        label: 'Tìm',
        command: [...ME, 'tab'],
        inputs: [
          { name: 'tu', label: 'Mã đơn hoặc tên khách', kind: 'text', default: inputs.tu ?? '' },
          { name: 'trang_thai', label: 'Trạng thái', kind: 'choice', choices: STATUSES },
          { name: 'tu_ngay', label: 'Từ ngày (không lọc, chỉ làm mẫu)', kind: 'date' },
        ],
      },
      { label: 'Hiện tất cả', command: [...ME, 'tab'] },
    ],
  };
}

// Màn hình của một đơn: ba phần, phần cuối là luồng tin nhắn có ô để gửi tin.
function detail(ma, sent) {
  const o = ORDERS.find((x) => x.ma === ma);
  if (!o) {
    return { view: 'text', text: `Không có đơn ${ma}.`, actions: [{ label: 'Quay lại', command: [...ME, 'tab'] }] };
  }
  const messages = [
    {
      author: 'Nguyễn Văn A',
      time: '2026-12-15 09:30',
      text: `Đã nhận đơn ${o.ma}.\nBản vẽ kèm bên dưới.`,
      // Ảnh và tệp kèm là đường dẫn đầy đủ tới tệp trên máy.
      images: [join(HERE, 'mau.png')],
      files: [
        { name: 'plugin.toml', path: join(HERE, 'plugin.toml') },
        { name: 'ghi-chu.txt (chỉ có tên)' },
      ],
    },
    { author: 'Trần Thị B', time: '2026-12-15 10:05', text: 'Chữ có <b>thẻ</b> vẫn hiện nguyên văn.' },
  ];
  if (sent) {
    const files = sent.tep ? [{ name: sent.tep.split(/[\\/]/).pop(), path: sent.tep }] : [];
    messages.push({ author: 'Bạn', time: 'vừa xong', text: sent.noi_dung ?? '', files });
  }
  return {
    view: 'sections',
    sections: [
      { title: 'Thông tin', view: 'text', text: `Mã đơn: ${o.ma}\nKhách: ${o.khach}\nTrạng thái: ${o.trang_thai}` },
      {
        title: 'Việc cần làm',
        view: 'list',
        items: [
          { title: 'Đọc bản vẽ', subtitle: 'xong' },
          { title: 'Trải phẳng', subtitle: 'đang làm' },
        ],
      },
      {
        title: 'Trao đổi',
        view: 'thread',
        messages,
        actions: [
          {
            label: 'Gửi',
            // Mã đơn do plugin tự đặt vào lệnh; chữ người dùng nhập chỉ đi qua stdin.
            command: [...ME, 'gui', o.ma],
            timeout_s: 60,
            inputs: [
              { name: 'noi_dung', label: 'Nội dung', kind: 'multiline', required: true },
              { name: 'tep', label: 'Tệp kèm', kind: 'file' },
            ],
          },
        ],
      },
    ],
    actions: [{ label: 'Quay lại danh sách', command: [...ME, 'tab'] }],
  };
}

const [mode, arg] = process.argv.slice(2);
const data = stdin();
const screen =
  mode === 'chi-tiet' ? detail(data.row) : mode === 'gui' ? detail(arg, data.inputs ?? {}) : tab(data.inputs);
process.stdout.write(JSON.stringify(screen));
