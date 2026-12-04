## Contributing

Contributions to Execution Intelligence are welcome. Use the steps below to propose a change.

1. **Fork the Repository**: Start by forking the repository to your GitHub account.

2. **Clone Your Fork**: Clone the forked repository to your local machine:

   ```bash
   gh repo fork ranajahanzaib/hyperliquid-execution-performance --clone
   cd hyperliquid-execution-performance
   ```

3. **Create a Branch**: Create a new branch for your feature or bug fix:

   ```bash
   git checkout -b feature-name
   ```

4. **Make Changes**: Follow the existing code style and update relevant documentation.

5. **Commit Changes**: Commit your changes with a clear and descriptive message:

   ```bash
   git commit -m "Add detailed description of the changes"
   ```

6. **Push Changes**: Push your changes to your fork:

   ```bash
   git push origin feature-name
   ```

7. **Submit a Pull Request**: Open a pull request to `main`. Describe the change, its motivation, and any user-visible or analytical effects.

8. **Review and Feedback**: Respond to review comments and update the pull request as needed.

### Guidelines

- Ensure your code follows the existing style and conventions.
- Include tests for any new functionality or bug fixes.
- Run `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm typecheck`, `pnpm lint`, and `pnpm test` for changes that affect those areas.
- Do not commit source datasets, generated Parquet files, local environment files, or credentials.

### Issues

Report bugs or suggest enhancements through [GitHub Issues](https://github.com/ranajahanzaib/hyperliquid-execution-performance/issues). Include reproduction steps and relevant environment details; do not post security vulnerabilities publicly.
