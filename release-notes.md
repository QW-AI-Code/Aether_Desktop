# Aether Desktop 1.6.0 — release notes

<div dir="ltr" align="left">

Aether Core 2.4.0 remains the engine version (unmodified). Only what is new in 1.6.0 is listed here.

## New: Lantern as a connection mode (experimental)

Lantern's open-source client core ([radiance](https://github.com/getlantern/radiance), GPL-3.0) now runs inside Aether Desktop, the same way Psiphon and Tor do. **You do not enter any server**: on its first start Lantern registers an anonymous free user, fetches its own server list through its own anti-censorship fetcher (domain fronting and similar) and connects by itself. Lantern is free and has no data cap in Iran.

Two new modes, at the end of the list (same as Aether Mobile):

| Mode | Path | Exit |
|---|---|---|
| **Lantern** | you → Lantern → internet | a Lantern server |
| **Lantern → Psiphon** | you → Lantern → Psiphon → internet | Psiphon |

**How to use it**

1. **Settings → Connection → Network backend** → choose **Lantern** (or **Lantern → Psiphon**). The **connection chain** builder offers Lantern as a node as well: one node `Lantern`, or two nodes `Lantern → Psiphon`.
2. Click **Connect**. The **first** connect can take one to three minutes while Lantern creates its anonymous user and downloads its configuration; later connects are faster.
3. If **Lantern** alone does not get through, try **Lantern → Psiphon**. If neither works on this network, go back to Aether, Tor or Psiphon.

How it runs: `engine\lantern\lantern.exe` is radiance built with its `novpn` tag plus Aether's small launcher (`native/lantern/aetherlantern`). It listens on `127.0.0.1` only, runs without a console inside the same "die with the app" job object as `xray.exe` and `tor.exe`, and stops with the session. The session reuses the custom-config machinery: **Lantern** behaves like a solo config, **Lantern → Psiphon** like `Config → Psiphon` (the engine runs as plain Psiphon dialled through Lantern). The leak guard scopes its STUN/IPv6 blocks to browsers during a Lantern session so Lantern itself is not refused.

Limits: experimental; Lantern's servers belong to Lantern, so its exit is theirs; Lantern can only be the first hop. The CI builds Lantern from a pinned radiance commit and **never fails the release because of it**: if that build breaks (for example on x86), the installer ships without `engine\lantern` and choosing a Lantern mode says *"This build has no Lantern core"*. Every other mode is unaffected.

## Psiphon: Conduit (in-proxy volunteers) switched on

Psiphon Conduit routes Psiphon users through devices of volunteers abroad, and keeps working where Psiphon's own server addresses are blocked. The engine used to offer Psiphon no in-proxy protocol at all. It is now **on** whenever Psiphon reaches its network **by itself** (the **Psiphon → Config** chains), through the engine's own `--psiphon-config` overlay, with up to half of the connection attempts allowed to use a volunteer. Nothing to set. With a hop in front of Psiphon (Aether → Psiphon, Tor → Psiphon, Lantern → Psiphon, Config → Psiphon) nothing changes, because Conduit needs direct UDP (WebRTC) that a SOCKS hop cannot carry.


## MASQUE server name (SNI) list with automatic selection (ticket #151)

According to user reports, on some IPv4 networks MASQUE over HTTP/2 is disrupted while the handshake carries the engine's built-in name `www.cloudflare.com`, and that `chatgpt.com` got through on the same line.

- The default MASQUE server name is now **`chatgpt.com`**.
- **Settings → Connection → MASQUE server name (SNI)** holds an editable list, one name per line. The default list is `chatgpt.com`, `www.chatgpt.com`, `chat.openai.com`, `speed.cloudflare.com`, `www.speedtest.net`.
- **Add suggested names** appends a longer list (`ws.chatgpt.com`, `tcr9i.chat.openai.com`, `chess.com`, `grok.com`, `github.com`, `speedtest.net`, `npmjs.com`, …); **Restore defaults** brings back the default five.
- Input is validated: blank lines, duplicates and entries that are not a host name are dropped (the invalid ones are named under the field). An empty list uses the defaults. The list is part of the saved profile, so it survives a restart and every reconnect.
- Before connecting, every name gets a short TLS handshake to the MASQUE edge **on the current network** (a ClientHello only; nothing else is sent). Names the network blocks move to the end of the list.
- When a MASQUE / MASQUE×2 / Gool attempt fails, the next attempt uses the next name.
- The name that carried real traffic (the smart gate passed) is remembered for that network and tried first next time. The section shows which name was verified on this network and which were blocked.
- A name typed under *TLS fingerprint & API → MASQUE server name* is still tried first.

**How to enter your own names:** open Settings → Connection → MASQUE server name (SNI) and type one name per line, for example:

```
chatgpt.com
speed.cloudflare.com
www.speedtest.net
```

Results can differ between operators.

## Fixes

- **Kill switch (#47):** the kill-switch firewall rule is removed after the final connection failure and when the app is closed, so the whole PC is no longer left without internet.
- **WebRTC (#46):** with Windows Firewall switched off, or another firewall in charge, a healthy connection is no longer refused because of the WebRTC check. The WebRTC warning stays visible.
- **Public Wi-Fi sign-in (captive portal, port of mobile #117):** while Aether is connected, the Windows *Sign in to network* page and the browsers' portal checks (`www.msftconnecttest.com`, `www.msftncsi.com`, `detectportal.firefox.com`, `connectivitycheck.gstatic.com`, `captive.apple.com`, `neverssl.com`) now go straight to the Wi-Fi network instead of into the tunnel. The proxy bypass also covers the whole private range `172.16.0.0/12` (it stopped at `172.16.x.x`) and link-local `169.254.0.0/16`, where hotel, airport and café login pages usually are. A portal whose login page is on a public host name still has to be opened while disconnected, and with the kill switch on, browsers can only use the tunnel.

## Bundled components

- **Tor** Expert Bundle **16.0.4** (official digests from `sha256sums-signed-build.txt`); 15.0.23 stays as the fallback when 16.0.4 cannot be downloaded.
- **lyrebird:** the build tries the newest upstream tag (in each of its spellings, e.g. `lyrebird-0.8.1` / `0.9.0`) and falls back to `lyrebird-0.6.1`.
- **Psiphon** (used by Aether → Psiphon and Tor → Psiphon) is built from the compatible CluvexStudio fork commit `2956a96`; the previous pin is the fallback. Upstream Psiphon 2.0.44 was deliberately not used: it lacks the CDN-fronted transports Aether needs.
- **Security:** the engine's locked dependencies get the same security floors as the mobile build (`rustls` 0.23.46, `rustls-webpki` 0.103.16, `webpki-roots` 1.0.10, `zstd` 0.14.3, `ctutils` 0.4.4, `serde_json` 1.0.157), and the app's own `serde_json` is 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659).

</div>

<div dir="rtl" align="right">

<h1 dir="rtl" align="right">اتر ویندوز <span dir="ltr">1.6.0</span></h1>

<p dir="rtl" align="right">هستهٔ موتور همچنان <span dir="ltr">Aether Core 2.4.0</span> (دست‌نخورده) است. در این‌جا فقط تازه‌های نسخهٔ <span dir="ltr">1.6.0</span> آمده است.</p>

<h2 dir="rtl" align="right">تازه: لنترن به‌عنوان حالت اتصال (آزمایشی)</h2>

<p dir="rtl" align="right">هستهٔ متن‌باز کلاینت لنترن (<a href="https://github.com/getlantern/radiance"><span dir="ltr">radiance</span></a>، مجوز <span dir="ltr">GPL-3.0</span>) حالا مثل سایفون و تور داخل اتر ویندوز اجرا می‌شود. <strong>لازم نیست هیچ سروری وارد کنید</strong>: لنترن در اولین اجرا یک کاربر رایگان و ناشناس می‌سازد، فهرست سرورهایش را با روش‌های ضدسانسور خودش (مثل <span dir="ltr">Domain Fronting</span>) دریافت می‌کند و خودش وصل می‌شود. لنترن در ایران رایگان و بدون محدودیت حجم است.</p>

<p dir="rtl" align="right">دو حالت تازه، در انتهای فهرست (همانند اتر موبایل):</p>

<table dir="rtl">
<thead><tr><th>حالت</th><th>مسیر</th><th>خروجی</th></tr></thead>
<tbody>
<tr><td><strong><span dir="ltr">Lantern</span></strong></td><td>شما ← لنترن ← اینترنت</td><td>یک سرور لنترن</td></tr>
<tr><td><strong><span dir="ltr">Lantern → Psiphon</span></strong></td><td>شما ← لنترن ← سایفون ← اینترنت</td><td>سایفون</td></tr>
</tbody>
</table>

<p dir="rtl" align="right"><strong>روش استفاده</strong></p>

<ol dir="rtl" align="right">
<li>«تنظیمات ← اتصال ← بک‌اند شبکه» را باز کنید و <strong><span dir="ltr">Lantern</span></strong> (یا <strong><span dir="ltr">Lantern → Psiphon</span></strong>) را انتخاب کنید. در سازندهٔ <strong>زنجیرهٔ اتصال</strong> هم لنترن به‌عنوان یک نود آمده است: یک نود <span dir="ltr">Lantern</span>، یا دو نود <span dir="ltr">Lantern → Psiphon</span>.</li>
<li>روی «اتصال» کلیک کنید. <strong>اولین</strong> اتصال ممکن است یک تا سه دقیقه طول بکشد، چون لنترن کاربر ناشناسش را می‌سازد و تنظیماتش را دانلود می‌کند؛ اتصال‌های بعدی سریع‌ترند.</li>
<li>اگر <strong><span dir="ltr">Lantern</span></strong> به‌تنهایی رد نشد، <strong><span dir="ltr">Lantern → Psiphon</span></strong> را امتحان کنید. اگر هیچ‌کدام روی این شبکه کار نکرد، به اتر، تور یا سایفون برگردید.</li>
</ol>

<p dir="rtl" align="right">نحوهٔ اجرا: <span dir="ltr">engine\lantern\lantern.exe</span> همان <span dir="ltr">radiance</span> است که با برچسب <span dir="ltr">novpn</span> و همراه راه‌انداز کوچک اتر (<span dir="ltr">native/lantern/aetherlantern</span>) ساخته شده است. فقط روی <span dir="ltr">127.0.0.1</span> گوش می‌دهد، بدون پنجرهٔ کنسول و داخل همان <span dir="ltr">Job Object</span> «با برنامه بمیر» که <span dir="ltr">xray.exe</span> و <span dir="ltr">tor.exe</span> در آن‌اند اجرا می‌شود و با پایان نشست متوقف می‌شود. نشست از همان سازوکار کانفیگ سفارشی استفاده می‌کند: <strong><span dir="ltr">Lantern</span></strong> مثل یک کانفیگ تنها رفتار می‌کند و <strong><span dir="ltr">Lantern → Psiphon</span></strong> مثل <span dir="ltr">Config → Psiphon</span> (موتور به‌صورت سایفون خالص از داخل لنترن وصل می‌شود). در نشست لنترن، گارد نشتی بلوک‌های <span dir="ltr">STUN/IPv6</span> را فقط روی مرورگرها می‌گذارد تا خود لنترن مسدود نشود. تله‌متری لنترن خاموش است.</p>

<p dir="rtl" align="right">محدودیت‌ها: آزمایشی است؛ سرورها متعلق به لنترن‌اند و خروجی هم مال آن‌هاست؛ لنترن فقط می‌تواند هاپ اول باشد. CI لنترن را از یک کامیت ثابت <span dir="ltr">radiance</span> می‌سازد و <strong>هرگز به‌خاطر آن انتشار را متوقف نمی‌کند</strong>: اگر ساخت آن شکست بخورد (مثلاً برای <span dir="ltr">x86</span>)، نصب‌کننده بدون <span dir="ltr">engine\lantern</span> ساخته می‌شود و انتخاب حالت لنترن پیام «این نسخه هستهٔ لنترن را ندارد» می‌دهد. بقیهٔ حالت‌ها تغییری نمی‌کنند.</p>

<h2 dir="rtl" align="right">سایفون: <span dir="ltr">Conduit</span> (داوطلبان <span dir="ltr">in-proxy</span>) روشن شد</h2>

<p dir="rtl" align="right"><span dir="ltr">Psiphon Conduit</span> کاربران سایفون را از دستگاه داوطلبان خارج از کشور عبور می‌دهد و جایی که آدرس سرورهای خود سایفون مسدود است هم کار می‌کند. موتور قبلاً هیچ پروتکل <span dir="ltr">in-proxy</span>ای به سایفون پیشنهاد نمی‌داد. حالا هر وقت سایفون <strong>خودش مستقیم</strong> به شبکه‌اش وصل شود (زنجیره‌های <strong><span dir="ltr">Psiphon → Config</span></strong>)، <span dir="ltr">Conduit</span> از طریق روکش <span dir="ltr">--psiphon-config</span> خود موتور <strong>روشن</strong> است و تا نیمی از تلاش‌های اتصال می‌توانند از یک داوطلب استفاده کنند. تنظیمی لازم ندارد. وقتی هاپ دیگری جلوی سایفون باشد (<span dir="ltr">Aether → Psiphon</span>، <span dir="ltr">Tor → Psiphon</span>، <span dir="ltr">Lantern → Psiphon</span>، <span dir="ltr">Config → Psiphon</span>) چیزی تغییر نمی‌کند، چون <span dir="ltr">Conduit</span> به <span dir="ltr">UDP</span> مستقیم (<span dir="ltr">WebRTC</span>) نیاز دارد که از یک هاپ <span dir="ltr">SOCKS</span> رد نمی‌شود.</p>

<h2 dir="rtl" align="right">فهرست نام سرور <span dir="ltr">MASQUE</span> <span dir="ltr">(SNI)</span> با انتخاب خودکار (تیکت <span dir="ltr">#151</span>)</h2>

<p dir="rtl" align="right">طبق گزارش کاربران، اتصال <span dir="ltr">MASQUE</span> روی <span dir="ltr">HTTP/2</span> در بعضی شبکه‌های <span dir="ltr">IPv4</span> با نام پیش‌فرض <span dir="ltr">www.cloudflare.com</span> دچار اختلال شده و <span dir="ltr">chatgpt.com</span> روی همان خط جواب داده است.</p>

<ul dir="rtl" align="right">
<li>نام سرور پیش‌فرض <span dir="ltr">MASQUE</span> حالا <strong><span dir="ltr">chatgpt.com</span></strong> است.</li>
<li>در «تنظیمات ← اتصال ← نام سرور <span dir="ltr">MASQUE (SNI)</span>» یک فهرست قابل ویرایش هست؛ هر نام در یک خط. فهرست پیش‌فرض: <span dir="ltr">chatgpt.com</span>، <span dir="ltr">www.chatgpt.com</span>، <span dir="ltr">chat.openai.com</span>، <span dir="ltr">speed.cloudflare.com</span>، <span dir="ltr">www.speedtest.net</span>.</li>
<li>دکمهٔ «افزودن نام‌های پیشنهادی» فهرست بلندتری اضافه می‌کند و «بازگردانی پیش‌فرض» همان پنج نام اولیه را برمی‌گرداند.</li>
<li>ورودی اعتبارسنجی می‌شود: خط خالی، نام تکراری و ورودی‌ای که نام سرور نیست حذف می‌شود. اگر فهرست خالی بماند، فهرست پیش‌فرض استفاده می‌شود. فهرست بعد از بستن برنامه و هر اتصال دوباره حفظ می‌شود.</li>
<li>پیش از اتصال، هر نام روی <strong>همین شبکه</strong> با یک دست‌دهی کوتاه تست می‌شود و نام‌های مسدود به انتهای فهرست می‌روند.</li>
<li>اگر تلاش <span dir="ltr">MASQUE</span>، <span dir="ltr">MASQUE×2</span> یا <span dir="ltr">Gool</span> شکست بخورد، تلاش بعدی با نام بعدی انجام می‌شود.</li>
<li>نامی که ترافیک واقعی از آن رد شد برای همان شبکه ذخیره می‌شود و دفعهٔ بعد اول امتحان می‌شود. همان بخش نشان می‌دهد کدام نام روی این شبکه تأیید شد.</li>
</ul>

<p dir="rtl" align="right"><strong>چطور نام‌ها را وارد کنم؟</strong> «تنظیمات ← اتصال ← نام سرور <span dir="ltr">MASQUE (SNI)</span>» را باز کنید و هر نام را در یک خط بنویسید؛ مثلاً:</p>

<div dir="ltr" align="left">

```
chatgpt.com
speed.cloudflare.com
www.speedtest.net
```

</div>

<p dir="rtl" align="right">نتیجه ممکن است بسته به اپراتور فرق کند.</p>

<h2 dir="rtl" align="right">رفع اشکال‌ها</h2>

<ul dir="rtl" align="right">
<li><strong>کیل‌سوییچ (<span dir="ltr">#47</span>):</strong> قاعدهٔ فایروال کیل‌سوییچ بعد از شکست نهایی اتصال و هنگام بستن برنامه پاک می‌شود و دیگر اینترنت کل سیستم قطع نمی‌ماند.</li>
<li><strong><span dir="ltr">WebRTC</span> (<span dir="ltr">#46</span>):</strong> وقتی فایروال ویندوز خاموش است یا فایروال دیگری فعال است، یک اتصال سالم دیگر به‌خاطر آزمون <span dir="ltr">WebRTC</span> رد نمی‌شود؛ هشدار آن همچنان نمایش داده می‌شود.</li>
<li><strong>ورود به <span dir="ltr">Wi-Fi</span> عمومی (<span dir="ltr">Captive Portal</span>، هم‌تای تیکت <span dir="ltr">#117</span> موبایل):</strong> وقتی اتر وصل است، صفحهٔ «ورود به شبکه»ی ویندوز و بررسی‌های <span dir="ltr">Captive Portal</span> مرورگرها (<span dir="ltr">www.msftconnecttest.com</span>، <span dir="ltr">www.msftncsi.com</span>، <span dir="ltr">detectportal.firefox.com</span>، <span dir="ltr">connectivitycheck.gstatic.com</span>، <span dir="ltr">captive.apple.com</span>، <span dir="ltr">neverssl.com</span>) حالا مستقیم به شبکهٔ <span dir="ltr">Wi-Fi</span> می‌روند، نه داخل تونل. استثنای پروکسی هم حالا کل بازهٔ خصوصی <span dir="ltr">172.16.0.0/12</span> (قبلاً فقط <span dir="ltr">172.16.x.x</span>) و <span dir="ltr">169.254.0.0/16</span> را می‌گیرد؛ همان‌جایی که صفحهٔ ورود هتل، فرودگاه و کافه معمولاً هست. صفحهٔ ورودی که روی یک نام اینترنتی عمومی باشد هنوز باید در حالت قطع باز شود، و با کیل‌سوییچ روشن، مرورگرها فقط از تونل استفاده می‌کنند.</li>
</ul>

<h2 dir="rtl" align="right">اجزای همراه</h2>

<ul dir="rtl" align="right">
<li><span dir="ltr">Tor</span> به <span dir="ltr">16.0.4</span> رسید (دایجست رسمی)؛ <span dir="ltr">15.0.23</span> پشتیبان می‌ماند.</li>
<li><span dir="ltr">lyrebird</span> تازه‌ترین تگ بالادست را امتحان می‌کند و در صورت شکست به <span dir="ltr">0.6.1</span> برمی‌گردد.</li>
<li><span dir="ltr">Psiphon</span> روی کامیت سازگار <span dir="ltr">2956a96</span> ساخته می‌شود (پین قبلی پشتیبان است). <span dir="ltr">Psiphon 2.0.44</span> عمداً استفاده نشد، چون ترابرهای پشت <span dir="ltr">CDN</span> را که اتر لازم دارد ندارد.</li>
<li><strong>امنیت:</strong> وابستگی‌های قفل‌شدهٔ موتور همان کف امنیتی نسخهٔ موبایل را می‌گیرند (<span dir="ltr">rustls 0.23.46</span>، <span dir="ltr">rustls-webpki 0.103.16</span>، <span dir="ltr">webpki-roots 1.0.10</span>، <span dir="ltr">zstd 0.14.3</span>، <span dir="ltr">ctutils 0.4.4</span>، <span dir="ltr">serde_json 1.0.157</span>) و <span dir="ltr">serde_json</span> خود برنامه هم <span dir="ltr">1.0.157</span> است (<span dir="ltr">RUSTSEC-2026-0649</span>، <span dir="ltr">RUSTSEC-2026-0650</span>، <span dir="ltr">RUSTSEC-2026-0659</span>).</li>
</ul>

</div>
