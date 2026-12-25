use oaktree_guard::Rule;

use crate::folder::assert_lines;

#[test]
fn yaml_comments_are_refused() {
    assert_lines(
        ".github/workflows/a.yml",
        Rule::YamlComment,
        &[
            ("# a\nb: 1\n", &[1]),
            ("b: 1 # a\n", &[1]),
            ("b: 1\t# a\n", &[1]),
            ("b: # a\n  c: 1\n", &[1]),
            ("b: #fff\n", &[1]),
            ("b: '#' # a\n", &[1]),
            ("b: 'it''s' # a\n", &[1]),
            ("b: \"\\\\\" # a\n", &[1]),
            ("b: it's # a\nc: it's # d\n", &[1, 2]),
            ("b: say \"x # a\"\n", &[1]),
            ("b: x\n  'y # a'\n", &[2]),
            ("- b # a\n- # c\n", &[1, 2]),
            ("b: [1, # a\n  2] # c\n", &[1, 2]),
            ("b: {c: d} # a\n", &[1]),
            ("--- # a\nb: 1\n... # c\n", &[1, 3]),
            ("b: !tag # a\n  c\n", &[1]),
            ("b: &x c # a\nd: *x # e\n", &[1, 2]),
            ("b: 1\r\n# a\r\n", &[2]),
            ("\u{feff}# a\n", &[1]),
        ],
    );
}

#[test]
fn a_shell_comment_in_a_yaml_block_is_refused() {
    assert_lines(
        "a.yaml",
        Rule::YamlComment,
        &[
            ("run: |\n  # a\n  cargo build\n", &[2]),
            ("run: |\n\n  cargo build\n    # a\n\n  # c\nnext: 1\n", &[4, 6]),
            ("run: >-\n  cargo build\n  # a\n", &[3]),
            ("run: | # a\n  cargo build\n", &[1]),
            ("run: |2-\n    x\n  # a\n", &[3]),
            ("- name: x\n  run: |\n    # a\n    \"\n  if: 'x' # c\n", &[3, 5]),
            ("- |\n # a\n- >\n  b\n", &[2]),
            ("--- |\n# a\nb\n", &[2]),
            ("run: |\n  '\nnext: 1 # a\n", &[3]),
            ("run: |\n# a\nnext: 1\n", &[2]),
            ("run: !tag |\n  \"\n  # a\nnext: 1 # b\n", &[3, 4]),
            ("run:\n  |\n   \"\n   # a\nnext: 1 # b\n", &[4, 5]),
            ("run: |\n  #!/bin/sh\n", &[2]),
            ("run:\n# a\n  |\n \"\nnext: 1 # b\n", &[2, 5]),
        ],
    );
}

#[test]
fn a_hash_inside_a_yaml_value_passes() {
    assert_lines(
        "a.yml",
        Rule::YamlComment,
        &[
            ("uses: a/b#c\n", &[]),
            ("url: https://oaktree.invalid/#top\n", &[]),
            ("b: '#fff'\nc: \"#fff\"\n", &[]),
            ("b: 'it''s # in'\n", &[]),
            ("b: \"\\\" # in\"\n", &[]),
            ("b: 'two\n  # lines'\n", &[]),
            ("b: \"two\n  # lines\"\n", &[]),
            ("'# b': 1\n\"# c\": 2\n", &[]),
            ("b: [a#b, '# in', \"# in\"]\n", &[]),
            ("b: {c: '# in', \"d\":'# in'}\n", &[]),
            ("- '# in'\n- - \"# in\"\n", &[]),
            ("b: !tag '# in'\nc: &x '# in'\n", &[]),
            ("b: a:'x#y\n", &[]),
            ("b: x\n'c': '# in'\n", &[]),
            ("- b: x\n  'c # in': y\n", &[]),
            ("run: |\n  echo ${#name} $# a#b\n  test 'x' \"# in\"\n", &[]),
            ("run: |\n  it's\nnext: '# in'\n", &[]),
            ("- run: |\n    \"\n  b: '# in'\n", &[]),
            ("--- '# in'\n", &[]),
            ("? '# in'\n: '# in'\n", &[]),
            ("!t : |\n  a # in\n", &[]),
        ],
    );
}
