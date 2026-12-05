"""Sinh docs/board-map.md (sơ đồ Mermaid của board AHWorkflow, giai đoạn G2 rồi G1) từ GitHub và tasks.md.

Chạy: python tools/board-map/build.py   (cần `gh` đã đăng nhập)
Phụ thuộc giữa các việc lấy từ docs/specs/<giai đoạn>/tasks.md; trạng thái và PR lấy từ GitHub.
"""
import json, re, subprocess, sys
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPO, OWNER, PROJECT = "hungna51/ahworkflow", "hungna51", "1"

# Tên ngắn dùng trong sơ đồ, câu giải thích dùng trong bảng.
VI = {
    "T1": ("Kiểu cổng, luật nối dây", "Mỗi cổng mang loại dữ liệu nào (chữ, json, file, ảnh, thư mục) và khi nào hai cổng nối được: cùng loại, hoặc loại con nối vào loại cha."),
    "T2": ("Đọc và kiểm tra luồng", "Đọc `workflow.json` và từ chối luồng sai: dây sai loại, có vòng, cổng không tồn tại, file mới hơn engine. Có lệnh `ahw validate`."),
    "T3": ("Lưu hàng đợi, chống mất", "Lưu hàng đợi job xuống đĩa theo cách ghi an toàn, tắt máy giữa chừng không mất dữ liệu. Có khóa để mỗi luồng chỉ chạy một engine."),
    "T4": ("Sự kiện và nhật ký", "Phát sự kiện khi job đi qua khối và ghi vào `events.jsonl`. Có kho dịch vụ chung cho khối và plugin."),
    "T5": ("Danh sách loại khối", "Nơi khối có sẵn và plugin cùng đăng ký loại khối (cổng, cấu hình). Kèm plugin giả để chạy test."),
    "T6": ("Xử lý một job", "Cho một job đi qua một khối theo 5 bước an toàn. Gồm `ahw trigger` (tạo job) và `ahw step` (chạy một nhịp)."),
    "T7": ("Chạy liên tục", "Mỗi khối một vòng lặp riêng, nhiều job cùng lúc, nhánh độc lập không chặn nhau. Gồm `ahw run`."),
    "T8": ("Thử lại, tạm dừng", "Khối lỗi thì thử lại (nghỉ 1s, 2s, 4s…), hết lượt thì tạm dừng và giữ hàng đợi. Có `ahw pause` và `ahw resume`."),
    "T9": ("Hồi phục sau khi tắt", "Mở lại sau khi bị tắt đột ngột: job chạy dở được chạy lại ở đúng khối, job đã xong chỉ giao tiếp, không giao hai lần."),
    "T10": ("Gọi chương trình ngoài", "Khối gọi plugin: JSON vào qua stdin, JSON ra qua stdout; mã thoát khác 0 hoặc quá 10 phút là lỗi."),
    "T11": ("Rẽ nhánh theo điều kiện", "Khối If: chuyển job sang nhánh true hoặc false theo biểu thức CEL, sai cú pháp bị từ chối khi nạp luồng."),
    "T12": ("Gộp các nhánh", "Khối Merge chế độ nhánh: chỉ chạy khi job đã có dữ liệu ở mọi cổng vào."),
    "T13": ("Chia việc, gom kết quả", "Khối Chia tách danh sách thành job con chạy song song; Merge chế độ gom chờ đủ rồi gộp đúng thứ tự."),
    "T14": ("Theo dõi thư mục", "Mỗi file mới (đứng yên 2 giây) tạo một job; file được chép vào job, file gốc giữ nguyên."),
    "T15": ("Xem job, luồng mẫu", "Lệnh `ahw job` xem job đã qua khối nào và dừng vì sao; kèm 5 luồng mẫu trong `examples/` để nghiệm thu G1."),
}
LANES = ["Backlog", "Ready", "Building", "QA", "Review", "Blocked", "Done"]
LANE_VN = {"Backlog": "Chờ làm", "Ready": "Sẵn sàng", "Building": "Đang làm", "QA": "Đang kiểm", "Review": "Đang duyệt", "Blocked": "Chờ người", "Done": "Xong"}
FILL = {"Backlog": "#e5e7eb,#6b7280,#111827", "Ready": "#dbeafe,#2563eb,#111827", "Building": "#fef3c7,#d97706,#111827",
        "QA": "#ede9fe,#7c3aed,#111827", "Review": "#cffafe,#0891b2,#111827", "Blocked": "#fee2e2,#dc2626,#111827", "Done": "#dcfce7,#16a34a,#111827"}


def gh(*a):
    r = subprocess.run(["gh", *a], capture_output=True, text=True, encoding="utf-8", check=True)
    return r.stdout


PHASES = [("G2", "G2-canvas", "V", 39), ("G1", "G1-engine", "T", 15)]


def section(phase, folder, prefix, expect, issues, status, prs):
    tasks, what = {}, {}
    for line in (ROOT / f"docs/specs/{folder}/tasks.md").read_text(encoding="utf-8").splitlines():
        m = re.match(rf"\|\s*({prefix}\d+)\s*\|(.*)\|\s*([^|]*?)\s*\|$", line.strip())
        if m:
            tasks[m[1]] = [d.strip() for d in m[3].split(",") if d.strip()]
            what[m[1]] = m[2].split("|")[0].strip()
    assert len(tasks) == expect, f"{folder}/tasks.md có {len(tasks)} việc, kỳ vọng {expect}"

    num, title = {}, {}
    for i in sorted(issues, key=lambda i: (i["state"] == "OPEN", i["number"])):  # issue đang mở, số lớn nhất, ghi sau cùng
        m = re.search(rf"[Vv]iệc ({prefix}\d+) trong `[^`]*tasks\.md`", i["body"])
        if m:
            num[m[1]] = i["number"]
            title[m[1]] = re.sub(r"^\S+ \[\w+\] ", "", i["title"])
    missing = [t for t in tasks if t not in num]
    assert not missing, f"thiếu issue cho {missing}"
    if prefix == "T":
        short = {t: VI[t][0] for t in tasks}
        long = {t: VI[t][1] for t in tasks}
    else:
        short = {t: title[t].split(": ", 1)[-1] for t in tasks}
        long = what

    def pr_of(n):
        p = next((p for p in prs if re.match(rf"issue-{n}-", p["headRefName"])), None)
        return f"[#{p['number']}](https://github.com/{REPO}/pull/{p['number']}) ({p['state']})" if p else "chưa có"

    order = sorted(tasks, key=lambda t: int(t[1:]))
    st = {t: status.get(num[t], "Backlog") for t in order}
    out = ["flowchart LR"]
    for t in order:
        out.append(f'    {t}["{t} · #{num[t]}<br/>{short[t].replace(chr(34), chr(39))}"]:::{st[t]}')
    for t in order:
        for d in tasks[t]:
            out.append(f"    {d} --> {t}")
    for lane, c in FILL.items():
        f, s, k = c.split(",")
        out.append(f"    classDef {lane} fill:{f},stroke:{s},color:{k},stroke-width:2px")
    count = {l: sum(1 for t in order if st[t] == l) for l in LANES}
    rows = [f"| {t} | [#{num[t]}](https://github.com/{REPO}/issues/{num[t]}) | {LANE_VN[st[t]]} | {long[t].replace('|', '/')} | {pr_of(num[t])} |" for t in order]
    md = f"""## Giai đoạn {phase}

Tóm tắt: {" · ".join(f"{LANE_VN[l]} {count[l]}" for l in LANES if count[l])}.

```mermaid
{chr(10).join(out)}
```

| Việc | Issue | Cột | Làm gì | PR |
|---|---|---|---|---|
{chr(10).join(rows)}

Chi tiết từng việc: `docs/specs/{folder}/tasks.md`. Bộ test khóa: `docs/specs/{folder}/tests.md`.
"""
    assert md.count(":::") == expect and md.count(" --> ") == sum(len(v) for v in tasks.values())
    return md, count


def main():
    issues = json.loads(gh("issue", "list", "--repo", REPO, "--state", "all", "--limit", "300", "--json", "number,title,state,body"))
    items = json.loads(gh("project", "item-list", PROJECT, "--owner", OWNER, "--format", "json", "--limit", "300"))["items"]
    status = {i["content"]["number"]: i.get("status", "Backlog") for i in items if i["content"].get("number")}
    prs = json.loads(gh("pr", "list", "--repo", REPO, "--state", "all", "--limit", "300", "--json", "number,headRefName,state"))
    parts, counts = [], {}
    for phase, folder, prefix, expect in PHASES:
        md, counts[phase] = section(phase, folder, prefix, expect, issues, status, prs)
        parts.append(md)
    head = f"""# Bản đồ board AHWorkflow

File này do `tools/board-map/build.py` sinh ra, đừng sửa tay. Cập nhật: {datetime.now():%Y-%m-%d %H:%M}.
Mũi tên A → B nghĩa là B phải đợi A xong. Màu là cột trên [board](https://github.com/users/{OWNER}/projects/{PROJECT}).

"""
    (ROOT / "docs/board-map.md").write_text(head + "\n".join(parts), encoding="utf-8", newline="\n")
    print("ghi docs/board-map.md:", counts)


if __name__ == "__main__":
    sys.exit(main())
