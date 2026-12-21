# Aether Desktop 1.7.0 — release notes

<div dir="ltr" align="left">

Aether Core raised to **2.5.0** (from 2.4.0). Only what is new in 1.7.0 is listed here.

## Engine core updated to 2.5.0

The vendored Aether engine was raised from core **2.4.0** to **2.5.0**. Upstream split the connection logic into its own modules — MASQUE, Masque-in-Masque, Gool and WireGuard each now live in their own file instead of one large entry point. Every behaviour the desktop app had already tuned on top of the engine was carried forward onto the new structure and re-verified, in particular:

- The netstack's TCP congestion control (`socket-tcp-cubic`), which the upload-speed fix depends on.
- The quick-reconnect RTT/handshake budget for MASQUE and WireGuard/Gool, and the scan RTT floor that follows a rejected cached endpoint.
- The `Tor → Psiphon` and `Psiphon → Config` connection-chain tracing (`AETHER_CHAIN_TRACE`), and the Masque-in-Masque QUIC-first attempt with its HTTP/2 fallback.
- The custom-TCP-upstream SNI policy (omitting clear SNI only on the app's own custom TCP path).

None of this changes anything you need to set — it is the same tuned behaviour, running on the refreshed engine.

### Engine: NAT64 prefix support

The engine can now reach IPv4-only services from an IPv6-only network through a NAT64 prefix (automatic, a country code, or an explicit `/96` prefix). A new "NAT64 prefix" field was added next to the API host setting (Settings > Advanced) to set it; left empty, it stays off.

### Fixed

- **WebRTC leak guard refusing a healthy connection behind a third-party firewall (#48).** On a host where a security suite (e.g. ESET) is the real packet filter while Windows Firewall still reports itself ON, the guard's rules installed but had no effect, and the connection was refused anyway. The app now checks the Windows Security Center for a registered third-party firewall product and treats Windows Firewall as advisory once one is active, the same way it already did when Windows Firewall was off.
- **Modern Firefox-based browsers (Zen, LibreWolf, Floorp, Waterfox) were not covered by the leak guard.** Their process was not blocked from direct UDP and their WebRTC policy was never written, so they could leak the real IP over WebRTC even with the guard "active". All four are now covered the same way Firefox is.
- **Disabling Kill Switch did not restore internet by itself; IPv6 leak protection also had to be turned off (#49).** The IPv6 leak-protection rule blocked all outbound IPv6 for the whole PC, independently of whether the tunnel itself was up - so a stuck or failing session could look like a total internet outage. It is now scoped to browser processes only, the same way the Tor-pipeline case already proved safe, so neither toggle can take the rest of the system offline.
- The leak-guard log now states the actual evidence behind a refusal (installed rules, Windows Firewall state, and any third-party firewall found) instead of only the final verdict.

### Build

- `native/aether` was raised to the upstream 2.5.0 tree; `UPSTREAM-SHA256SUMS` and `CORE_PORT_PATCHES.json` were regenerated against it so `scripts/check-core-pristine.py` keeps passing.
- The engine's `Cargo.lock` was refreshed against core 2.5.0; the `smoltcp` pin the upload-speed fix depends on was kept as-is, since upstream's feature list still ships without a congestion-control algorithm.
- `boring` / `tokio-boring` raised to 5.3 (unchanged dependency set otherwise).

</div>

<div dir="rtl" align="right">

هستهٔ اتر از <span dir="ltr">**2.4.0**</span> به <span dir="ltr">**2.5.0**</span> رسید. در اینجا فقط تازه‌های نسخهٔ <bdi>1.7.0</bdi> آمده است.

## موتور هسته به نسخهٔ 2.5.0 ارتقا یافت

موتور اتر از هستهٔ <bdi>2.4.0</bdi> به <bdi>2.5.0</bdi> رسید. نسخهٔ بالادست منطق اتصال را به ماژول‌های جداگانه تقسیم کرده — <bdi>MASQUE</bdi>، <bdi>Masque-in-Masque</bdi>، <bdi>Gool</bdi> و <bdi>WireGuard</bdi> هرکدام حالا فایل خودشان را دارند، به‌جای یک نقطهٔ ورود بزرگ. هر رفتاری که برنامهٔ دسکتاپ قبلاً روی موتور تنظیم کرده بود، روی ساختار جدید بازبینی و حفظ شد؛ به‌خصوص:

- کنترل ازدحام <bdi>TCP</bdi> شبکهٔ موتور (<bdi>socket-tcp-cubic</bdi>) که رفع مشکل کندی آپلود به آن وابسته است.
- بودجهٔ <bdi>RTT</bdi>/زمان اتصال‌برقراری برای اتصال سریع <bdi>MASQUE</bdi> و <bdi>WireGuard</bdi>/<bdi>Gool</bdi>، و «کف <bdi>RTT</bdi>» اسکن بعد از رد یک اتصال ذخیره‌شده.
- ردیابی زنجیرهٔ اتصال <bdi>Tor → Psiphon</bdi> و <bdi>Psiphon → Config</bdi> (<bdi>AETHER_CHAIN_TRACE</bdi>)، و تلاش اول با <bdi>QUIC</bdi> در <bdi>Masque-in-Masque</bdi> با بازگشت به <bdi>HTTP/2</bdi>.
- سیاست <bdi>SNI</bdi> در مسیر <bdi>TCP</bdi> اختصاصی سفارشی (حذف <bdi>SNI</bdi> آشکار فقط روی مسیر اختصاصی خودِ برنامه).

هیچ‌کدام از این‌ها چیزی را برای تنظیم شما تغییر نمی‌دهد — همان رفتار تنظیم‌شدهٔ قبلی است، روی موتور تازه‌شده.

### موتور: پشتیبانی از پیشوند NAT64

موتور حالا می‌تواند از یک شبکهٔ فقط-<bdi>IPv6</bdi>، از طریق پیشوند <bdi>NAT64</bdi> (خودکار، کد کشور، یا پیشوند <bdi>/96</bdi> دستی)، به سرویس‌های <bdi>IPv4</bdi> برسد. فیلد تازهٔ «پیشوند NAT64» کنار هاست <bdi>API</bdi> (تنظیمات > پیشرفته) اضافه شد؛ خالی بماند یعنی خاموش.

### رفع‌شده

- **رد شدن اتصال سالم توسط گارد نشتی WebRTC پشت فایروال شخص ثالث.** روی سیستمی که یک آنتی‌ویروس/فایروال دیگر (مثل ESET) فیلتر واقعی است ولی فایروال ویندوز هنوز وضعیتش را «روشن» نشان می‌دهد، قاعده‌های گارد نصب می‌شدند ولی هیچ اثری نداشتند و اتصال سالم رد می‌شد. حالا برنامه Security Center ویندوز را برای فایروال شخص ثالث بررسی می‌کند و در آن حالت، وضعیت فایروال ویندوز را فقط هشداری می‌داند — دقیقاً مثل زمانی که خودِ فایروال ویندوز خاموش است.
- **مرورگرهای مبتنی بر فایرفاکس (Zen، LibreWolf، Floorp، Waterfox) زیر پوشش گارد نشتی نبودند.** نه UDP مستقیم‌شان بسته می‌شد و نه سیاست WebRTC برایشان نوشته می‌شد، پس می‌توانستند حتی با «گارد فعال» آی‌پی واقعی را از راه WebRTC لو بدهند. حالا هر چهار مورد دقیقاً مثل فایرفاکس پوشش داده می‌شوند.
- **خاموش‌کردن Kill Switch به‌تنهایی اینترنت را برنمی‌گرداند؛ باید محافظت نشتی IPv6 را هم خاموش می‌کردید.** قاعدهٔ محافظت نشتی IPv6 کل IPv6 خروجی سیستم را می‌بست، صرف‌نظر از اینکه تونل بالا بود یا نه — پس یک نشست گیرکرده یا ناموفق می‌توانست شبیه قطعی کامل اینترنت به‌نظر برسد. این قاعده حالا فقط به فرایندهای مرورگر محدود شده، دقیقاً همان‌طور که در حالت زنجیرهٔ تور قبلاً امن ثابت شده بود؛ پس هیچ‌کدام از این دو کلید دیگر بقیهٔ سیستم را آفلاین نمی‌کند.
- لاگ گارد نشتی حالا شواهد واقعیِ پشتِ هر ردشدن را می‌نویسد (تعداد قاعده‌های نصب‌شده، وضعیت فایروال ویندوز، و هر فایروال شخص ثالثی که پیدا شده) نه فقط حکم نهایی.

### بیلد

- <bdi>native/aether</bdi> به درخت بالادستِ <bdi>2.5.0</bdi> ارتقا یافت؛ <bdi>UPSTREAM-SHA256SUMS</bdi> و <bdi>CORE_PORT_PATCHES.json</bdi> دوباره روی آن ساخته شدند تا <bdi>scripts/check-core-pristine.py</bdi> همچنان قبول کند.
- فایل قفل وابستگی‌های موتور (<bdi>Cargo.lock</bdi>) با هستهٔ <bdi>2.5.0</bdi> هم‌تراز شد؛ پین نسخهٔ <bdi>smoltcp</bdi> که رفع مشکل کندی آپلود به آن وابسته است دست‌نخورده نگه داشته شد.
- <bdi>boring</bdi> / <bdi>tokio-boring</bdi> به <bdi>5.3</bdi> رسید (بقیهٔ وابستگی‌ها تغییری نکردند).

</div>
