-- "Conquistas" saiu da tela de experiências: cada conquista vira uma linha
-- "• ..." no fim da descrição. A coluna achievements_json continua existindo
-- (compatibilidade com backups); só fica vazia depois da cópia.
UPDATE experiences
SET description = CASE
        WHEN description IS NULL OR trim(description) = '' THEN bullets.text
        ELSE rtrim(description) || char(10) || bullets.text
    END,
    achievements_json = '[]'
FROM (
    SELECT e.id AS experience_id,
           group_concat('• ' || trim(j.value), char(10)) AS text
    FROM experiences e, json_each(e.achievements_json) j
    WHERE json_valid(e.achievements_json) AND trim(j.value) <> ''
    GROUP BY e.id
) AS bullets
WHERE bullets.experience_id = experiences.id;
