"""Choose a unit-test package for a small push. Empty output means full test."""
import re
import subprocess
import sys

# Only existing, module-local calculations qualify. Never infer safety from
# a file suffix alone: a new rule or a cross-module change needs the full suite.
RULES = {
    'achievement': {'AchievementCatalogDecoder', 'AchievementCatalogRules', 'AchievementRewards'},
    'bond': {'BondRules'},
    'calendar': {'CalendarDateRange', 'CalendarPrivateItemOccurrences', 'CalendarRewardText'},
    'operator': {'GarrisonSearch', 'OperatorGrowthRules', 'OperatorHuajiRules', 'OperatorLevelBreakthroughRules',
                 'OperatorOddityValidation', 'OperatorPanelCalculator', 'OperatorRelationshipCatalog',
                 'OperatorRequirementRules', 'OperatorResetRules', 'PanelRuleValidation'},
    'recruitment': {'RecruitmentAgentStatistics', 'RecruitmentGoldStatistics', 'RecruitmentUpStatus'},
    'star': {'StarBreakthroughRules', 'StarStoneCatalog'},
}


def scope(base):
    if not re.fullmatch('[0-9a-f]{40}', base):
        return ''
    if subprocess.run(['git', 'merge-base', '--is-ancestor', base, 'HEAD'], stderr=subprocess.DEVNULL).returncode:
        return ''
    # Compare against the last successful workspace, including any pushes
    # cancelled by concurrency. Renames, deletions and mixed changes fall back.
    diff = subprocess.check_output(['git', 'diff', '--name-status', '--no-renames', '-z',
                                    base, 'HEAD', '--', ':/backend', ':/frontend/scripts/portraits',
                                    ':/.github/workflows']).split(b'\0')
    if len(diff) != 3 or diff[0] != b'M':
        return ''
    match = re.fullmatch(rb'backend/src/main/kotlin/com/lhs/share/hub/service/([a-z]+)/([A-Za-z0-9]+)\.kt', diff[1])
    if not match:
        return ''
    domain, name = (part.decode() for part in match.groups())
    if name not in RULES.get(domain, ()):
        return ''
    return f'com.lhs.share.hub.service.{domain}.*'


if __name__ == '__main__':
    print(scope(sys.argv[1]))
