/** Ikon garis 24px — satu grid, satu ketebalan 1.7, sudut membulat. Tanpa dependensi. */

type P = { className?: string; size?: number | string };
const S = (d: string) =>
  function Icon({ className, size = 20 }: P) {
    return (
      <svg className={className} viewBox="0 0 24 24" width={size} height={size} fill="none"
        stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round"
        aria-hidden="true" focusable="false">
        {d.split("|").map((p, i) => <path key={i} d={p} />)}
      </svg>
    );
  };

/* informasi */
export const Info = S("M12 21.4a9.4 9.4 0 1 0 0-18.8 9.4 9.4 0 0 0 0 18.8|M12 11.2v5.6|M12 7.6h.01");

/* navigasi */
export const Home = S("M3.2 10.4 12 3.4l8.8 7|M5.7 9.3V19a1.6 1.6 0 0 0 1.6 1.6h9.4a1.6 1.6 0 0 0 1.6-1.6V9.3|M9.9 20.6v-5.9h4.2v5.9");
export const Swap = S("M3.8 9h14.2|M14.6 5.4 18.2 9l-3.6 3.6|M20.2 15H6|M9.4 11.4 5.8 15l3.6 3.6");
export const Wallet = S("M20.4 8.9V7.4a2 2 0 0 0-2-2H6.3A2.8 2.8 0 0 0 3.5 8.2v8.4a2.6 2.6 0 0 0 2.6 2.6h12.3a2 2 0 0 0 2-2v-1.4|M20.6 9.9h-3.9a2.3 2.3 0 0 0 0 4.6h3.9z");
export const Stack = S("m12 3.4 8.2 4.2-8.2 4.2-8.2-4.2z|m3.8 12.1 8.2 4.2 8.2-4.2|m3.8 16.4 8.2 4.2 8.2-4.2");
export const Receipt = S("M6.6 3.5h10.8a1 1 0 0 1 1 1v15.9l-3.1-1.9-3.3 1.9-3.3-1.9-3.1 1.9V4.5a1 1 0 0 1 1-1z|M9.3 8.2h5.4|M9.3 12.1h5.4");
export const Chart = S("M4 20.4V10.6|M10 20.4V3.9|M16 20.4v-6.2|M21.4 20.4H2.9");
export const Grid = S("M4.4 4.4h5.9v5.9H4.4z|M13.7 4.4h5.9v5.9h-5.9z|M4.4 13.7h5.9v5.9H4.4z|M13.7 13.7h5.9v5.9h-5.9z");
export const Users = S("M9.3 11.4a3.6 3.6 0 1 0 0-7.2 3.6 3.6 0 0 0 0 7.2|M2.6 20.4c0-3.2 3-5.5 6.7-5.5s6.7 2.3 6.7 5.5|M16.4 4.6a3.6 3.6 0 0 1 0 6.8|M18.6 20.4c0-2.3-1-4.1-2.6-5.1");
export const Repeat = S("M4.4 9.4a5.2 5.2 0 0 1 5.2-5.2h8.6|M15.4 1.4 18.6 4.2l-3.2 3.2|M19.6 14.6a5.2 5.2 0 0 1-5.2 5.2H5.8|M8.6 16.6 5.4 19.8l3.2 3.2");
export const Settings = S("M12 15.2a3.2 3.2 0 1 0 0-6.4 3.2 3.2 0 0 0 0 6.4|M19.3 13.1a7.4 7.4 0 0 0 0-2.2l2-1.5-1.9-3.3-2.3 1a7.4 7.4 0 0 0-1.9-1.1l-.3-2.5h-3.8l-.3 2.5a7.4 7.4 0 0 0-1.9 1.1l-2.3-1L4.7 9.4l2 1.5a7.4 7.4 0 0 0 0 2.2l-2 1.5 1.9 3.3 2.3-1a7.4 7.4 0 0 0 1.9 1.1l.3 2.5h3.8l.3-2.5a7.4 7.4 0 0 0 1.9-1.1l2.3 1 1.9-3.3z");
export const Target = S("M12 20.6a8.6 8.6 0 1 0 0-17.2 8.6 8.6 0 0 0 0 17.2|M12 16.4a4.4 4.4 0 1 0 0-8.8 4.4 4.4 0 0 0 0 8.8|M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2");

/* aksi */
export const Plus = S("M12 5.2v13.6|M5.2 12h13.6");
export const Close = S("m6.4 6.4 11.2 11.2|M17.6 6.4 6.4 17.6");
export const Check = S("m5 12.4 4.6 4.6L19 6.9");
export const Bell = S("M18.1 9.4a6.1 6.1 0 1 0-12.2 0c0 4.6-1.6 6.1-1.6 6.1h15.4s-1.6-1.5-1.6-6.1|M10.4 19.6a1.9 1.9 0 0 0 3.2 0");
export const Filter = S("M3.6 6.2h16.8|M6.8 12h10.4|M10 17.8h3.9");
export const Download = S("M12 4v10.4|m7.8 10.6 4.2 4.2 4.2-4.2|M4.4 19.4h15.2");
export const Upload = S("M12 20.2V9.4|m7.8 13.2 4.2-4.2 4.2 4.2|M4.4 4.6h15.2");
export const Camera = S("M4.4 8.3h2.8l1.5-2.1h6.6l1.5 2.1h2.8a1 1 0 0 1 1 1v8.7a1 1 0 0 1-1 1H4.4a1 1 0 0 1-1-1V9.3a1 1 0 0 1 1-1z|M12 16.1a3 3 0 1 0 0-6 3 3 0 0 0 0 6");
export const Search = S("M11.2 4.3a6.9 6.9 0 1 0 0 13.8 6.9 6.9 0 0 0 0-13.8|m16.2 16.2 3.9 3.9");
export const Menu = S("M4 7.4h16|M4 12h16|M4 16.6h16");

/* arah & tren */
export const ArrowDown = S("M12 4.6v14.2|m6.4 13.4 5.6 5.6 5.6-5.6");
export const ArrowUp = S("M12 19.4V5.2|m6.4 10.6 5.6-5.6 5.6 5.6");
export const TrendUp = S("m3.4 16.4 5.4-5.4 3.4 3.4 8.4-8.4|M15.4 5.9h5.2v5.2");
export const TrendDown = S("m3.4 7.6 5.4 5.4 3.4-3.4 8.4 8.4|M15.4 18.1h5.2v-5.2");
export const Chevron = S("m9.6 6.2 5.8 5.8-5.8 5.8");
export const ChevronDown = S("m6.2 9.6 5.8 5.8 5.8-5.8");
export const ArrowRight = S("M4.6 12h13.6|M13.6 7.4 18.2 12l-4.6 4.6");

/* tema */
export const Sun = S("M12 4.4V2.2|M12 21.8v-2.2|M4.4 12H2.2|M21.8 12h-2.2|M6.4 6.4 4.8 4.8|M19.2 19.2l-1.6-1.6|M17.6 6.4l1.6-1.6|M4.8 19.2l1.6-1.6|M12 8.1a3.9 3.9 0 1 0 0 7.8 3.9 3.9 0 0 0 0-7.8");
export const Moon = S("M20.2 14.6A8.6 8.6 0 0 1 9.4 3.8a8.6 8.6 0 1 0 10.8 10.8");
