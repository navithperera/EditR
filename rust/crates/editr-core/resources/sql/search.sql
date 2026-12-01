-- Statements matching a query, best first, up to a sensitivity level.
SELECT statements.path, statements.title, notes.updated,
       snippet(statement_search, 0, '[', ']', ' … ', 24) AS snippet,
       statements.heading, statements.sub, statements.line, statements.text, statements.id
FROM statement_search
JOIN statements ON statements.id = statement_search.rowid
JOIN notes ON notes.path = statements.path
WHERE statement_search MATCH :query
  AND (:note_type IS NULL OR notes.note_type = :note_type)
  AND statements.level <= :max_level
ORDER BY bm25(statement_search, 1.0, 0.5, 1.5), statements.path, statements.line
LIMIT :result_limit;
