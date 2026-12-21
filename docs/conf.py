import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import _stubs

_stubs.install()

project = "rcrd"
author = "DA-344"
project_copyright = f"%Y, {author}"

extensions = [
    "sphinx.ext.autodoc",
    "sphinx.ext.extlinks",
    "sphinx.ext.intersphinx",
    "sphinx.ext.napoleon",
    "sphinx.ext.viewcode",
    "sphinx_copybutton",
    "_rcrd_ext",
]
exclude_patterns = ["_build"]
needs_sphinx = "9.2"
nitpicky = True
# "type[Any]" in an annotation could also be one of the attributes called "type".
suppress_warnings = ["ref.python"]

html_theme = "furo"
html_title = "rcrd"
html_static_path = ["_static"]
html_css_files = ["rcrd.css"]
pygments_style = "friendly"
pygments_dark_style = "github-dark"

intersphinx_mapping = {"python": ("https://docs.python.org/3", None)}
extlinks = {
    "example": ("https://github.com/DA-344/rcrd/blob/master/examples/%s", "%s"),
}

autodoc_member_order = "bysource"
autodoc_default_options = {"members": True, "show-inheritance": True}
autodoc_class_signature = "mixed"
autodoc_typehints = "signature"
autodoc_preserve_defaults = True
maximum_signature_line_length = 88
python_use_unqualified_type_names = True
add_module_names = False
toc_object_entries_show_parents = "hide"

napoleon_google_docstring = False
napoleon_numpy_docstring = True
napoleon_use_rtype = False
napoleon_use_ivar = True

rst_prolog = """
.. |coro| replace:: This function is a |coroutine_link|_.
.. |coroutine_link| replace:: *coroutine*
.. _coroutine_link: https://docs.python.org/3/library/asyncio-task.html#coroutine
"""
