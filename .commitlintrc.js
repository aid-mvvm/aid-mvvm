const Configuration = {
  extends: ["@commitlint/config-conventional"],
  plugins: [require("./lint")],
  rules: {
    "scope-case": [2, "always", "upper-case"],
    "header-max-length": [2, "always", 100],
    "header-pattern": [2, "always"],
    "body-leading-blank": [2, "always"],
    "body-max-line-length": [2, "always", 100],
    "body-min-length": [2, "always", 20],
    "body-empty": [2, "never"],
    "body-pattern": [2, "always"],
  },
};

module.exports = Configuration;
