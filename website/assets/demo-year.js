// The year in review inside the homepage demo: the app's page drawn from the made-up year in
// demo-data.js (`year`). It renders HTML only; demo.js owns the state, opens and closes the page
// and moves between cards. Like the rest of the demo it shares no code with the app.
(function () {
  "use strict";

  var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  var MONTH_LETTERS = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];
  var WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  // Heights of the archive's spines, in turn, so the books do not stand in a row like bricks.
  var SPINE_HEIGHTS = [100, 86, 94, 80, 91];

  // The colophon's orchid: the same drawing as the app's, with fewer points.
  var ORCHID = {"leaves": ["M70 292 75 274 79 257 85 241 91 225 98 209 106 194 115 180 124 167 133 154 144 143 156 133 168 123 180 114 192 107 205 100 218 95 232 91 246 88 260 87 275 87 289 89 304 92 304 92 289 89 275 87 260 86 246 87 232 90 218 93 204 98 191 104 178 112 166 120 154 130 143 141 132 153 122 165 112 178 103 193 95 208 88 223 82 240 77 257 72 274 70 292Z", "M78 294 75 280 72 266 69 252 68 238 67 224 66 211 66 198 66 185 68 172 70 160 73 147 77 135 81 124 86 113 91 102 98 91 105 81 112 71 121 61 130 52 139 44 150 36 150 36 139 44 129 52 120 61 112 70 104 80 96 90 90 101 84 112 79 123 74 135 71 147 68 159 66 172 64 185 63 198 63 211 63 225 65 238 67 252 69 266 73 280 78 294Z", "M66 294 63 288 60 282 56 276 53 270 50 265 47 259 43 254 40 248 37 243 34 238 31 232 28 227 25 222 22 217 20 212 17 207 14 202 12 198 9 193 7 188 4 183 2 178 2 178 4 183 6 188 9 193 11 198 13 203 16 208 18 213 21 218 24 223 26 228 29 234 32 239 36 244 39 249 41 255 45 260 48 266 51 271 55 277 58 283 62 288 66 294Z", "M74 292 81 285 88 278 96 272 103 265 111 259 119 254 127 248 135 243 143 238 152 235 160 231 169 228 178 225 187 223 196 221 205 219 214 219 222 218 231 218 240 219 249 220 258 222 258 222 249 220 240 219 231 218 222 217 213 217 204 218 195 219 186 221 177 223 168 226 160 229 151 233 142 237 134 241 125 246 117 251 109 257 101 263 94 270 87 277 80 284 74 292Z", "M72 294 74 286 76 279 79 272 81 265 84 258 86 252 89 245 92 239 95 233 99 228 103 223 106 218 110 213 114 209 119 204 123 200 128 197 133 193 138 190 143 187 148 184 154 182 154 182 148 184 143 187 138 190 132 193 127 196 122 200 118 203 113 208 109 212 105 217 101 222 97 227 94 233 91 238 87 244 84 251 82 257 79 264 77 271 75 278 73 286 72 294Z"], "flowers": ["M85 294 88 282 92 270 96 258 100 247 105 235 110 224 115 214 121 203 127 193 134 183 141 173 149 164 157 155 166 146 166 146 157 154 148 163 140 173 133 182 126 192 120 203 114 213 109 224 104 235 99 246 95 258 91 269 87 281 83 294Z", "M134 182 132 180 130 178 127 176 125 175 122 174 120 174 120 174 122 175 124 176 127 177 129 179 131 180 133 182Z", "M112 220 113 218 115 217 117 216 118 215 120 214 121 213 121 213 120 213 118 214 116 215 114 216 113 217 111 219Z", "M166 146 166 142 166 139 165 136 165 133 164 130 162 127 161 124 159 121 156 119 154 117 154 117 155 120 155 123 155 126 156 129 156 132 157 135 158 138 160 141 163 144 166 146Z", "M166 146 169 144 171 142 174 140 176 138 178 136 180 134 181 131 182 128 183 125 182 123 182 123 181 125 179 126 177 127 174 129 172 131 170 133 168 136 167 139 166 142 166 146Z", "M166 146 169 149 172 150 176 151 179 151 183 151 186 150 189 149 192 148 194 148 197 148 197 148 195 146 192 144 189 143 185 143 182 143 179 143 176 143 173 144 169 145 166 146Z", "M166 146 168 145 169 143 170 142 171 140 170 138 170 136 169 135 168 133 168 133 167 134 166 136 165 137 164 139 164 140 164 142 165 144 166 146Z", "M166 146 168 147 170 147 172 146 174 145 175 144 176 143 176 141 177 139 177 139 175 139 174 139 172 139 170 140 169 141 168 142 167 144 166 146Z", "M120 174 117 173 115 172 112 172 110 171 107 171 105 171 102 172 100 173 98 174 96 175 96 175 98 175 100 176 102 176 104 177 107 177 109 178 112 178 115 177 118 176 120 174Z", "M120 174 119 171 119 169 118 167 117 165 116 163 115 161 113 159 111 157 109 156 107 156 107 156 108 158 109 159 109 161 110 163 110 165 111 168 113 170 115 172 117 173 120 174Z", "M120 174 123 172 124 170 126 168 127 165 128 163 128 160 128 158 128 156 129 154 129 152 129 152 127 153 125 155 124 157 123 159 122 161 121 164 120 166 120 169 120 171 120 174Z", "M120 174 119 172 119 171 118 170 117 169 115 169 114 169 113 169 111 169 111 169 112 170 112 171 113 172 114 173 115 174 116 174 118 174 120 174Z", "M120 174 121 172 121 171 122 169 121 168 121 167 120 166 119 165 118 164 118 164 117 165 117 167 116 168 116 169 117 170 117 172 118 173 120 174Z", "M121 213 123 211 124 210 125 208 125 206 126 204 126 202 127 200 127 198 126 196 125 195 125 195 125 196 124 198 123 199 122 201 121 203 121 204 120 207 120 209 120 211 121 213Z", "M121 213 124 213 126 213 127 213 129 213 131 213 133 212 134 211 136 210 137 209 138 207 138 207 136 208 135 208 133 208 132 208 130 208 128 208 126 209 124 210 123 211 121 213Z", "M121 213 122 216 123 217 125 219 126 220 128 221 130 222 132 223 133 223 135 224 136 225 136 225 136 223 135 221 134 220 132 218 131 217 129 216 127 215 125 215 124 214 121 213Z", "M121 213 123 213 124 213 125 212 126 212 126 211 127 210 127 209 127 208 127 208 126 208 125 208 124 208 123 209 122 210 122 211 121 212 121 213Z", "M121 213 122 214 123 215 124 215 125 216 127 215 128 215 128 214 129 214 129 214 129 213 128 212 127 212 126 212 125 211 124 212 123 212 121 213Z"], "hearts": [[170.7, 141.1, 1.6], [173.2, 144.5, 1.3], [169.2, 146.7, 1.1], [120.2, 170.1, 1.6], [122.1, 172.7, 1.3], [119.0, 174.4, 1.1], [124.2, 211.3, 1.6], [124.9, 213.4, 1.3], [123.8, 214.7, 1.1]]};

  function esc(s) {
    return String(s).replace(/[&<>"]/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c];
    });
  }
  function int(n) { return Number(n).toLocaleString("en-US"); }
  function months(m) { return m[0] === m[1] ? MONTHS[m[0] - 1] : MONTHS[m[0] - 1] + "–" + MONTHS[m[1] - 1]; }
  function monthDay(d) { return MONTHS[parseInt(d.slice(5, 7), 10) - 1] + " " + parseInt(d.slice(8), 10); }
  function hash(s) {
    var h = 2166136261;
    for (var i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); }
    return (h >>> 0) / 4294967295;
  }
  // A sentence whose {0}, {1}… numbers are set apart from the words, as on the app's cards.
  function said(template, values) {
    return "<p>" + esc(template).replace(/\{(\d)\}/g, function (_, i) { return "<b>" + esc(values[i]) + "</b>"; }) + "</p>";
  }
  function vertical(text) { return /[一-鿿]/.test(text); }

  function make(D, agents, projects, today) {
    var Y = D.year;
    var T = Y.text;
    var nameOf = function (key) {
      var p = projects.filter(function (x) { return x.key === key; })[0];
      return p ? p.name : key;
    };
    // The months card's mapping: the top four projects take series 1 to 4, the rest "other".
    var colour = function (key) {
      var i = Y.top.indexOf(key);
      return i >= 0 && i < 4 ? "var(--dm-s" + (i + 1) + ")" : "var(--dm-s-other)";
    };
    var swatch = function (key) { return '<i class="dm-y-swatch" style="background:' + colour(key) + '"></i>'; };
    var tag = function (key, m) {
      return '<span class="dm-y-tag">' + (key ? swatch(key) + esc(nameOf(key)) + " · " : "") + esc(months(m)) + "</span>";
    };
    var seal = function () { return Y.seal ? '<div class="dm-y-seal" aria-hidden="true">' + esc(Y.seal) + "</div>" : ""; };

    var cards = [];
    var card = function (label, tone, cls, body) { cards.push({ label: label, tone: tone, cls: cls, body: body }); };

    /* ---- Cover: the year in large numerals over every day's activity ---- */
    (function () {
      var start = new Date(Date.UTC(Y.year, 0, 1));
      var lead = (start.getUTCDay() + 6) % 7;
      var cells = "";
      var monthMarks = "";
      var col = 0;
      for (var i = -lead, n = 0; ; i++, n++) {
        var d = new Date(Date.UTC(Y.year, 0, 1 + i));
        if (d.getUTCFullYear() > Y.year && n % 7 === 0) break;
        var iso = d.toISOString().slice(0, 10);
        if (n % 7 === 0) {
          col = n / 7;
          var firstOfMonth = d.getUTCDate() <= 7 && d.getUTCFullYear() === Y.year;
          if (firstOfMonth) monthMarks += '<span style="grid-column:' + (col + 1) + '">' + MONTHS[d.getUTCMonth()] + "</span>";
        }
        var cls;
        if (d.getUTCFullYear() !== Y.year) cls = "out";
        else if (iso < Y.since || iso > today) cls = "before";
        else {
          var wd = (d.getUTCDay() + 6) % 7;
          var month = Y.months[d.getUTCMonth()];
          var load = month.reduce(function (a, b) { return a + b; }, 0) / 140;
          var v = (Y.weekdays[wd] / 100) * load * (0.35 + hash(iso) * 0.9);
          cls = "lv-" + (v < 0.12 ? 0 : v < 0.32 ? 1 : v < 0.52 ? 2 : v < 0.72 ? 3 : 4);
        }
        if (iso === Y.busiest) cls = "lv-4 busiest";
        cells += '<i class="' + cls + '"' + (iso === Y.busiest ? ' title="Busiest day: ' + monthDay(iso) + '"' : "") + "></i>";
      }
      card("Year in review", "deep", "dm-y-cover",
        '<div class="dm-y-cover-top"><div><div class="dm-y-year">' + Y.year + '</div><div class="dm-y-cover-title">Year in review</div></div>' +
        '<div class="dm-y-cover-side">' + seal() + '<p class="dm-y-headline">' + esc(T.headline) + "</p>" +
        '<div class="dm-y-coverage"><span>Data since ' + monthDay(Y.since) + "</span><span>as of " + monthDay(today) + "</span><span>" + Y.activeDays + " active days</span></div></div></div>" +
        '<div class="dm-y-print"><div class="dm-y-print-grid" style="grid-template-columns:repeat(' + (col + 1) + ',1fr)">' + cells + "</div>" +
        '<div class="dm-y-print-months" style="grid-template-columns:repeat(' + (col + 1) + ',1fr)">' + monthMarks + "</div></div>");
    })();

    /* ---- The weight of the year ---- */
    (function () {
      var added = Y.lines[0], removed = Y.lines[1];
      var max = Math.max(added, removed);
      card("The weight of the year", "deep", "dm-y-weight",
        '<div class="dm-y-hero"><b>' + int(Y.hours) + "</b><span>hours</span></div>" +
        '<div class="dm-y-says">' +
        said("{0} eight-hour working days, spread over {1} days", [int(Math.round(Y.hours / 8)), Y.activeDays]) +
        said("{0} hours on an average active day; the longest run, {1} days in a row", [(Y.hours / Y.activeDays).toFixed(1), Y.longestRun]) +
        said("{0} sessions, {1} turns, {2} projects", [int(Y.sessions), int(Y.turns), Y.projectCount]) +
        "</div>" +
        '<div class="dm-y-lines" role="img" aria-label="' + int(added) + " lines written, " + int(removed) + ' deleted">' +
        '<div class="dm-y-line"><span>lines written</span><i style="width:' + (added / max) * 100 + '%"></i><b>' + int(added) + "</b></div>" +
        '<div class="dm-y-line removed"><span>lines deleted</span><i style="width:' + (removed / max) * 100 + '%"></i><b>' + int(removed) + "</b></div>" +
        '<p class="dm-y-muted">net ' + int(added - removed) + " lines · " + int(Y.files) + " files changed</p></div>");
    })();

    /* ---- Achievements, as a front page ---- */
    (function () {
      var lead = T.achievements.filter(function (a) { return a.lead; })[0];
      var rest = T.achievements.filter(function (a) { return !a.lead; });
      var item = function (a) {
        return '<li><div class="dm-y-item-head">' + tag(a.p, a.m) + (a.memorable ? '<span class="dm-y-mark">Memorable</span>' : "") + "</div><p>" + esc(a.t) + "</p></li>";
      };
      card("Achievements", "light", "dm-y-front",
        '<div class="dm-y-front-lead"><p class="dm-y-front-headline">' + esc(lead.t) + "</p>" +
        '<div class="dm-y-front-meta">' + tag(lead.p, lead.m) + '<span class="dm-y-mark">Milestone</span></div></div>' +
        '<ol class="dm-y-front-list">' + rest.map(item).join("") + "</ol>");
    })();

    /* ---- Chapters over the months ---- */
    (function () {
      var max = Math.max.apply(null, Y.months.map(function (m) { return m.reduce(function (a, b) { return a + b; }, 0); }));
      var n = T.chapters.length;
      var band = T.chapters.map(function (c, i) {
        // Shades of one hue, from the text colour to the accent, so they never read as projects.
        var mix = n > 1 ? Math.round((i / (n - 1)) * 100) : 0;
        return '<div class="dm-y-chapter" style="grid-column:' + c.from + " / " + (c.to + 1) + ";--shade:color-mix(in srgb, var(--c-accent) " + mix + '%, var(--c-fg))">' +
          "<b>" + esc(c.name) + '</b><span class="dm-y-muted">' + esc(months([c.from, c.to])) + "</span><p>" + esc(c.t) + "</p></div>";
      }).join("");
      var keys = Y.top.concat(["other"]);
      var bars = Y.months.map(function (m, i) {
        var total = m.reduce(function (a, b) { return a + b; }, 0);
        var segs = m.map(function (h, j) {
          return h ? '<i style="height:' + (h / max) * 100 + "%;background:" + (j < 4 ? colour(keys[j]) : "var(--dm-s-other)") + '"></i>' : "";
        }).join("");
        return '<div class="dm-y-month" title="' + MONTHS[i] + ": " + total + ' hours"><div class="dm-y-stack">' + segs + "</div><span>" + MONTH_LETTERS[i] + "</span></div>";
      }).join("");
      var legend = Y.top.map(function (k) { return "<span>" + swatch(k) + esc(nameOf(k)) + "</span>"; }).join("") +
        '<span><i class="dm-y-swatch" style="background:var(--dm-s-other)"></i>Other</span>';
      card("Chapters", "light", "dm-y-months",
        '<div class="dm-y-band">' + band + "</div>" +
        '<div class="dm-y-bars" role="img" aria-label="Active time per month, stacked by project">' + bars + "</div>" +
        '<div class="dm-y-legend">' + legend + "</div>");
    })();

    /* ---- The working day: a 24-hour ring ---- */
    (function () {
      var max = Math.max.apply(null, Y.hourly);
      var segs = "";
      for (var h = 0; h < 24; h++) {
        var a0 = ((h / 24) * 360 - 90) * (Math.PI / 180);
        var a1 = (((h + 0.86) / 24) * 360 - 90) * (Math.PI / 180);
        var r0 = 62, r1 = 62 + 8 + (Y.hourly[h] / max) * 46;
        var p = function (r, a) { return (100 + r * Math.cos(a)).toFixed(1) + " " + (100 + r * Math.sin(a)).toFixed(1); };
        var shade = Math.round(18 + (Y.hourly[h] / max) * 77);
        segs += '<path d="M' + p(r0, a0) + " L" + p(r1, a0) + " A" + r1 + " " + r1 + " 0 0 1 " + p(r1, a1) + " L" + p(r0, a1) + " A" + r0 + " " + r0 + " 0 0 0 " + p(r0, a0) + 'Z" style="fill:' +
          (h === Y.peakHour ? "var(--c-accent)" : "color-mix(in srgb, var(--c-fg) " + shade + "%, var(--c-bg))") + '"><title>' + h + ":00</title></path>";
      }
      var wmax = Math.max.apply(null, Y.weekdays);
      var week = Y.weekdays.map(function (v, i) {
        return '<div class="dm-y-wd' + (v === wmax ? " top" : "") + '"><i style="height:' + (v / wmax) * 100 + '%"></i><span>' + WEEKDAYS[i] + "</span></div>";
      }).join("");
      card("The working day", "deep", "dm-y-day",
        '<div class="dm-y-day-grid"><div class="dm-y-ring"><svg viewBox="0 0 200 200" role="img" aria-label="Active time in each hour of the day">' + segs +
        '</svg><div class="dm-y-ring-center"><b>' + Y.peakHour + ":00</b><span>the busiest hour</span></div></div>" +
        '<div class="dm-y-says">' +
        said("{0} to {1} holds {2} of the year's time", [Y.window[0] + ":00", Y.window[1] + ":00", Y.window[2] + "%"]) +
        said("{0} falls between 10 pm and 6 am", [Y.lateNight + "%"]) +
        said("The busiest day: {0}, {1}", [monthDay(Y.busiest), "14.2 hours"]) +
        '<div class="dm-y-week" role="img" aria-label="Active time on each day of the week">' + week + "</div></div></div>");
    })();

    /* ---- Agents and models ---- */
    (function () {
      var n = Y.agents.length;
      var band = Y.agents.map(function (a, i) {
        var shade = n > 1 ? Math.round(90 - (58 * i) / (n - 1)) : 90;
        return '<div style="flex-grow:' + a[1] + '"><i style="background:color-mix(in srgb, var(--c-fg) ' + shade + '%, var(--c-bg))"></i><b>' + a[1] + "%</b><span>" + esc(agents[a[0]]) + "</span></div>";
      }).join("");
      var wmax = Math.max.apply(null, Y.ways.map(function (w) { return w[1]; }));
      var ways = Y.ways.map(function (w) {
        return '<div class="dm-y-way"><b>' + w[1] + '%</b><div class="dm-y-way-bar"><i style="height:' + (w[1] / wmax) * 100 + '%"></i></div><span>' + esc(w[0]) + "</span></div>";
      }).join("");
      card("Agents and models", "deep", "dm-y-agents",
        '<div class="dm-y-agents-top"><div class="dm-y-hero"><b>' + esc(Y.tokens) + "</b><span>tokens</span></div>" +
        '<div class="dm-y-says">' + said("{0} of the input read from the cache", [Y.cacheHit + "%"]) +
        said("{0} models, through {1} agents", [Y.models, n]) + "</div></div>" +
        '<div class="dm-y-sub">Agents, by active time</div><div class="dm-y-band-row">' + band + "</div>" +
        '<div class="dm-y-sub">Ways of working, by tool calls</div><div class="dm-y-ways" style="grid-template-columns:repeat(' + Y.ways.length + ',1fr)">' + ways + "</div>");
    })();

    /* ---- One portrait per key project ---- */
    T.keys.forEach(function (k) {
      var col = Y.top.indexOf(k.p);
      var hours = Y.months.map(function (m) { return col >= 0 && col < 4 ? m[col] : 0; });
      var max = Math.max.apply(null, hours);
      var active = hours.map(function (h, i) { return h ? i + 1 : 0; }).filter(Boolean);
      var strip = hours.map(function (h, i) {
        return '<div title="' + MONTHS[i] + ": " + h + ' hours"><i style="height:' + (max ? (h / max) * 100 : 0) + "%;background:" + colour(k.p) + '"></i><span>' + MONTH_LETTERS[i] + "</span></div>";
      }).join("");
      var stones = k.milestones.map(function (m) {
        return '<li><div class="dm-y-item-head"><span class="dm-y-tag">' + esc(months(m.m)) + "</span>" + (m.memorable ? '<span class="dm-y-mark">Memorable</span>' : "") + "</div><p>" + esc(m.t) + "</p></li>";
      }).join("");
      card(nameOf(k.p), "light", "dm-y-portrait",
        '<div class="dm-y-portrait-top"><div><div class="dm-y-sub">Key project</div><h4 class="dm-y-portrait-name">' + swatch(k.p) + esc(nameOf(k.p)) + "</h4>" +
        '<p class="dm-y-muted">' + int(Y.keyHours[k.p]) + " hours · " + esc(months([active[0], active[active.length - 1]])) + "</p>" +
        '<p class="dm-y-essence">' + esc(k.essence) + '</p></div><div class="dm-y-strip">' + strip + "</div></div>" +
        '<ol class="dm-y-stones">' + stones + "</ol>");
    });

    /* ---- Other projects, as an index ---- */
    card("Other projects", "light", "dm-y-index",
      '<ol class="dm-y-index-list">' + T.others.map(function (o) {
        return '<li><div class="dm-y-index-head"><b>' + esc(o.p ? nameOf(o.p) : o.name) + '</b><span class="dm-y-leader"></span><span>' + o.hours + " hours · " + esc(months(o.m)) + "</span></div><p>" + esc(o.t) + "</p></li>";
      }).join("") + "</ol>");

    /* ---- Into the archive: the foundations as books on a shelf ---- */
    card("Foundations", "light", "dm-y-archive",
      '<div class="dm-y-shelf"><div class="dm-y-books">' + T.foundations.map(function (f, i) {
        return '<div class="dm-y-spine" style="height:' + SPINE_HEIGHTS[i % SPINE_HEIGHTS.length] + "%;background:" + colour(f.p) + '"><b>' + esc(f.name) + "</b><small>" + esc(nameOf(f.p)) + "</small></div>";
      }).join("") + '</div><div class="dm-y-archive-count"><b>' + T.foundations.length + "</b><span>foundations carried into next year</span></div></div>" +
      '<ol class="dm-y-notes" style="grid-template-columns:repeat(' + T.foundations.length + ',1fr)">' + T.foundations.map(function (f) {
        return "<li><div class=\"dm-y-item-head\"><span class=\"dm-y-tag\">" + swatch(f.p) + esc(f.name) + "</span></div><p>" + esc(f.t) + '</p><span class="dm-y-muted">' + esc(nameOf(f.p)) + "</span></li>";
      }).join("") + "</ol>");

    /* ---- The colophon ---- */
    function colophon(state) {
      var motto = T.mottos[state.motto % T.mottos.length];
      var isVertical = vertical(motto);
      var orchid = '<svg class="dm-y-orchid" viewBox="0 0 310 300" aria-hidden="true"><g fill="currentColor">' +
        ORCHID.leaves.map(function (d) { return '<path d="' + d + '"/>'; }).join("") +
        '</g><g fill="currentColor" opacity="0.55">' + ORCHID.flowers.map(function (d) { return '<path d="' + d + '"/>'; }).join("") +
        '</g><g class="dm-y-orchid-heart">' + ORCHID.hearts.map(function (c) { return '<circle cx="' + c[0] + '" cy="' + c[1] + '" r="' + c[2] + '"/>'; }).join("") + "</g></svg>";
      return '<div class="dm-y-colophon-body"><div class="dm-y-colophon-text">' + orchid +
        (Y.seal ? "" : '<div class="dm-y-closing-mark" aria-hidden="true"></div>') +
        '<p class="dm-y-closing">' + esc(T.closing) + "</p></div>" +
        '<figure class="dm-y-motto' + (isVertical ? " vertical" : "") + (state.writing ? " writing" : "") + '"><blockquote>' + (isVertical
        // A couplet stands as two columns, one clause each, the first on the right.
        ? motto.match(/[^\uff0c\uff1b\u3002]+[\uff0c\uff1b\u3002]?/g).map(function (l) { return "<span>" + esc(l) + "</span>"; }).join("")
        : esc(motto)) + "</blockquote>" + seal() + "</figure></div>" +
        '<footer class="dm-y-foot"><b>' + Y.year + "</b><span>Written from " + Y.monthsRead + " monthly reports</span><span>" + esc(Y.engine) + "</span>" +
        '<span class="dm-y-foot-actions"><button type="button" data-act="year-motto"' + (state.writing ? " disabled" : "") + ">" + (state.writing ? "Writing another motto…" : "Another motto") + "</button>" +
        '<button type="button" data-act="year-top">↑ Back to the start</button></span></footer>';
    }
    cards.push({ label: "Closing", tone: "lightest", cls: "dm-y-colophon", body: colophon });

    return cards;
  }

  function frame(c, i, state) {
    var body = typeof c.body === "function" ? c.body(state) : c.body;
    return '<section class="dm-yc dm-yc--' + c.tone + " " + c.cls + '">' +
      '<header class="dm-yc-head"><span class="dm-yc-num">' + (i < 9 ? "0" : "") + (i + 1) + "</span><h3>" + esc(c.label) + '</h3><span class="dm-yc-rule"></span></header>' +
      '<div class="dm-yc-body">' + body + "</div></section>";
  }

  window.LantaiDemoYear = {
    /** How many cards the page has. */
    count: function (D) { return make(D, {}, [], "9999-12-31").length; },
    /** The whole page: its bar, the cards and the dots. `state` is { card, motto, writing }. */
    page: function (D, agents, projects, today, state) {
      var Y = D.year;
      var cards = make(D, agents, projects, today);
      var dots = cards.map(function (c, i) {
        return '<button type="button" class="dm-y-dot' + (i === state.card ? " current" : "") + '" data-act="year-dot" data-card="' + i + '" aria-label="' + esc(c.label) + '"' +
          (i === state.card ? ' aria-current="step"' : "") + '><span class="dm-y-dot-label">' + esc(c.label) + "</span></button>";
      }).join("");
      return '<section class="dm-year">' +
        '<header class="dm-year-bar"><button type="button" class="dm-btn dm-btn-ghost dm-icon-btn" data-act="year-close" aria-label="Close the year in review" title="Close the year in review">' +
        '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 12H5M12 19l-7-7 7-7"/></svg></button>' +
        '<strong>Year in Review</strong><span class="dm-year-chip">' + Y.year + "</span>" +
        '<span class="dm-year-meta">by ' + esc(Y.engine) + " · written from " + Y.monthsRead + " monthly reports</span>" +
        '<button type="button" class="dm-btn dm-btn-ghost dm-btn-sm" data-act="unavailable">Copy as Markdown</button>' +
        '<button type="button" class="dm-btn dm-btn-primary dm-btn-sm" data-act="unavailable">Update</button></header>' +
        '<div class="dm-year-stage"><div class="dm-year-scroll" data-scroll="year" tabindex="-1">' +
        cards.map(function (c, i) { return frame(c, i, state); }).join("") +
        '</div><nav class="dm-y-dots" aria-label="Cards">' + dots + "</nav></div></section>";
    },
  };
})();
