# How to Contribute to libMyPaint

libMyPaint is a volunteer-run project, built and maintained by many
contributors. It is part of the wider MyPaint project. We welcome new
team members, and value feedback from anyone using this library, whether
they're artists using MyPaint and wanting new brush ending features, or
third party app developers building cool stuff with libmypaint. Most of
our documentation for new contributors can be found on the wiki:

* [How to report issues][1] - **please read** if you came here from the issue tracker.
* [Get Involved][2] - how you can help MyPaint improve and grow.

Note that MyPaint is released with a [Contributor Code of Conduct][3].
By participating in this project you agree to abide by its terms.

## libMyPaint specifics

After editing `brushsettings.json`, regenerate the Rust indices and C ABI
metadata tables from the repository root.

```sh
python3 generate.py --rust-indices > rust/src/brush/indices.rs
python3 generate.py --rust-metadata > rust/src/ffi/brush_settings/data.rs
```




[1]: https://github.com/mypaint/mypaint/wiki/Reporting-Bugs
[2]: https://github.com/mypaint/mypaint/wiki/Contributing
[3]: CODE_OF_CONDUCT.md
[4]: VERSIONING.md
