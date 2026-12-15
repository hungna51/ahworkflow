"""Plugin mẫu "Đơn mẫu": khối, công cụ và tab dùng dữ liệu đơn giả.

Cách gọi: python don_mau.py block|tool|tab. Cài đặt vào qua biến môi trường
AHW_SETTING_SO_DONG và AHW_SETTING_CHE_DO (xem plugin.toml). Không gọi mạng.
"""
import json
import os
import sys

sys.stdin.reconfigure(encoding="utf-8")

ORDERS = [
    ("A-1001", "Công ty Alpha", "Mới", 12),
    ("A-1002", "Công ty Beta", "Đang làm", 3),
    ("A-1003", "Công ty Gamma", "Chờ duyệt", 8),
    ("A-1004", "Công ty Delta", "Xong", 20),
    ("A-1005", "Công ty Epsilon", "Mới", 1),
]


def setting(key, default):
    return os.environ.get("AHW_SETTING_" + key, default)


def shown():
    return ORDERS[: int(float(setting("SO_DONG", "10")))]


def block():
    json.load(sys.stdin)
    out = {"so_don": len(shown()), "che_do": setting("CHE_DO", "nhanh")}
    print(json.dumps({"outputs": {"out": out}}))


def tool():
    args = json.load(sys.stdin)
    for code, customer, status, plates in ORDERS:
        if code == args.get("ma"):
            order = {"ma": code, "khach": customer, "trang_thai": status, "so_tam": plates}
            print(json.dumps({"result": order}))
            return
    print(json.dumps({"error": "không có đơn " + str(args.get("ma"))}))
    sys.exit(1)


def tab():
    json.load(sys.stdin)
    full = setting("CHE_DO", "nhanh") == "day-du"
    columns = ["Mã đơn", "Trạng thái"] + (["Khách hàng", "Số tấm"] if full else [])
    rows = [
        [c, s] + ([k, str(p)] if full else [])
        for c, k, s, p in shown()
    ]
    view = {
        "view": "table",
        "columns": columns,
        "rows": rows,
        "actions": [{"label": "Làm mới", "command": ["python", "don_mau.py", "tab"]}],
    }
    print(json.dumps(view))


if __name__ == "__main__":
    {"block": block, "tool": tool, "tab": tab}[sys.argv[1]]()
