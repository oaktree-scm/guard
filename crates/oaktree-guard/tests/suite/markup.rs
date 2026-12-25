use oaktree_guard::Rule;

use crate::folder::assert_lines;

#[test]
fn markup_comments_are_refused() {
    for name in ["a.svg", "a.html", "a.htm", "a.xml", "a.xhtml", "A.SVG"] {
        assert_lines(name, Rule::MarkupComment, &[("<a>\n<!-- a -->\n</a>\n", &[2])]);
    }
    assert_lines(
        "a.svg",
        Rule::MarkupComment,
        &[
            ("<?xml version=\"1.0\"?><!-- a\n b --><svg/>\n<!-- c -->\n", &[1, 3]),
            ("<!DOCTYPE svg [\n<!ENTITY a \"b\">\n<!-- a -->\n]><svg/>\n", &[3]),
            ("<svg>it's <!-- a --></svg>\n", &[1]),
            ("<svg a=\"'\"/><!-- a -->\n", &[1]),
            ("<svg>1 < 2 <!-- a --></svg>\n", &[1]),
            ("<style>\na{}\n/* a */\n</style>\n", &[3]),
            ("<style><![CDATA[\n/* a */\n]]></style>\n", &[2]),
            ("<svg:style>/* a */</svg:style>\n", &[1]),
            ("<style>a{b:\"/*\"} /* a */</style>\n", &[1]),
            ("<g fill=\"red\" style=\"fill:red /* a */\"/>\n", &[1]),
            ("<style/><g/><!-- a -->\n", &[1]),
            ("<!-- never closed", &[1]),
        ],
    );
}

#[test]
fn what_only_looks_like_a_markup_comment_passes() {
    assert_lines(
        "a.svg",
        Rule::MarkupComment,
        &[
            ("<svg fill=\"#fff\"><use href=\"#a\"/></svg>\n", &[]),
            ("<text><![CDATA[<!-- in -->]]></text>\n", &[]),
            ("<text title=\"<!-- in -->\"/>\n", &[]),
            ("<text title='a > <!-- in -->'/>\n", &[]),
            ("<text>accept: */* and image/*</text>\n", &[]),
            ("<!DOCTYPE svg [<!ENTITY a \"<!-- in -->\">]><svg/>\n", &[]),
            ("<style>a{b:\"/* in */\";c:url(data:image/*;x)}</style>\n", &[]),
            ("<text>&lt;!-- in --&gt;</text>\n", &[]),
        ],
    );
}
