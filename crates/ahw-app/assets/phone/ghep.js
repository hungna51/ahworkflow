const code = location.hash.slice(1);
const good = /^[0-9a-f]{64}$/.test(code);
document.getElementById('bad').hidden = good;
const open = document.getElementById('open');
open.hidden = !good;
if (good) open.href = `intent://ghep?dia=${encodeURIComponent(location.host)}&ma=${code}#Intent;scheme=ahw;package=vn.oft.ahw;end`;
