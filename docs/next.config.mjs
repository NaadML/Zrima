import createMDX from "@next/mdx";

const withMDX = createMDX({
  extension: /\.mdx?$/,
  options: {
    remarkPlugins: ["remark-gfm"],
  },
});

/** @type {import('next').NextConfig} */
const nextConfig = {
  pageExtensions: ["js", "jsx", "md", "mdx", "ts", "tsx"],
  agentRules: false,
  experimental: {
    agentUpgrade: false,
  },
  ...(process.env.ZRIMA_DOCS_STATIC === "1" ? { output: "export" } : {}),
};

export default withMDX(nextConfig);
