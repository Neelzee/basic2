package tree_sitter_basic2_test

import (
	"testing"

	tree_sitter "github.com/tree-sitter/go-tree-sitter"
	tree_sitter_basic2 "github.com/neelzee/basic2/bindings/go"
)

func TestCanLoadGrammar(t *testing.T) {
	language := tree_sitter.NewLanguage(tree_sitter_basic2.Language())
	if language == nil {
		t.Errorf("Error loading Basic2 grammar")
	}
}
